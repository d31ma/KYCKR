#![allow(clippy::expect_used)]

use kyckr::{
    HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions, WarmSettings,
    YonIsolationPolicy,
};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerRequest, HttpMethod};

struct WarmSharedFile;

impl WarmSharedFile {
    const REQUESTS: usize = 24;
    const HANDLER_PATH: &str = "server/workers/tally.go";
    const DATA_NAME: &str = "tally.json";
    const MODEL_PATH: &str = "server/models/Tally.go";
    const MODEL: &str = "type Tally struct {\n\tCount   int    `json:\"count\"`\n\tPadding string `json:\"padding\"`\n}\n";
    const HANDLER: &str = r#"import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"time"
)

type Handler struct{}

func (Handler) POST(request *http.Request) any {
	body, _ := io.ReadAll(request.Body)
	mode := string(body)
	if mode == "die-holding" {
		NamedLock{}.Hold("tally", func() error {
			os.Exit(29)
			return nil
		})
	}
	var failure error
	if mode == "locked" {
		failure = NamedLock{}.Hold("tally", Handler{}.addOne)
	} else {
		failure = Handler{}.addOne()
	}
	if failure != nil {
		return map[string]any{"pid": os.Getpid(), "error": failure.Error()}
	}
	return map[string]any{"pid": os.Getpid()}
}

func (Handler) addOne() error {
	path := "DATA_PATH"
	text, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	var tally Tally
	if err := json.Unmarshal(text, &tally); err != nil {
		return errors.New("half-written file seen")
	}
	time.Sleep(20 * time.Millisecond)
	tally.Count++
	tally.Padding = strings.Repeat("x", 200000)
	return Handler{}.replaceFile(path, tally)
}

func (Handler) replaceFile(path string, tally Tally) error {
	text, err := json.Marshal(tally)
	if err != nil {
		return err
	}
	temporary, err := os.CreateTemp(filepath.Dir(path), ".tally-*")
	if err != nil {
		return err
	}
	defer os.Remove(temporary.Name())
	if _, err := temporary.Write(text); err != nil {
		temporary.Close()
		return err
	}
	if err := temporary.Close(); err != nil {
		return err
	}
	return os.Rename(temporary.Name(), path)
}
"#;

    fn go_usable() -> bool {
        let found = Command::new("go")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        crate::support::toolchain::Toolchain::checked("go", found)
    }

    fn handler(root: &Path) -> HandlerSource {
        let data = root.join("data").join(Self::DATA_NAME);
        fs::create_dir_all(data.parent().expect("data parent")).expect("data directory");
        fs::write(&data, r#"{"count":0,"padding":""}"#).expect("data file");
        let model = root.join(Self::MODEL_PATH);
        fs::create_dir_all(model.parent().expect("model parent")).expect("model directory");
        fs::write(model, Self::MODEL).expect("model source");
        let path = root.join(Self::HANDLER_PATH);
        fs::create_dir_all(path.parent().expect("handler parent")).expect("handler directory");
        let text = Self::HANDLER.replace("DATA_PATH", &data.to_string_lossy());
        fs::write(path, text).expect("handler source");
        HandlerSource::discover(root, Self::HANDLER_PATH).expect("validated source")
    }

    fn count(root: &Path) -> u64 {
        let text = fs::read_to_string(root.join("data").join(Self::DATA_NAME)).expect("data");
        let value: serde_json::Value = serde_json::from_str(&text).expect("whole JSON");
        value["count"].as_u64().expect("count")
    }

    fn warm() -> HandlerSupervisor {
        HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation: YonIsolationPolicy::Warm(WarmSettings::new(1_000, Duration::from_mins(1))),
            default_timeout: Duration::from_secs(60),
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor")
    }

    fn request(id: &str, mode: &str) -> HandlerRequest {
        let mut request = HandlerRequest::route(id, "/tally", HttpMethod::Post);
        request.body = Some(HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: String::from(mode),
        });
        request
    }

    async fn answer(
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        id: String,
        mode: &str,
    ) -> serde_json::Value {
        let response = supervisor
            .invoke(
                source,
                &Self::request(&id, mode),
                &HandlerCancellation::default(),
            )
            .await
            .expect("Go response");
        let body = response.body.expect("body");
        serde_json::from_str(&body.data).expect("JSON answer")
    }

    async fn many(
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        mode: &str,
    ) -> Vec<serde_json::Value> {
        let calls = (0..Self::REQUESTS)
            .map(|index| Self::answer(supervisor, source, format!("tally_{mode}_{index}"), mode));
        futures_util::future::join_all(calls).await
    }

    fn processes(answers: &[serde_json::Value]) -> usize {
        let pids: HashSet<u64> = answers
            .iter()
            .map(|answer| answer["pid"].as_u64().expect("pid"))
            .collect();
        pids.len()
    }

    fn errors(answers: &[serde_json::Value]) -> Vec<String> {
        answers
            .iter()
            .filter_map(|answer| answer["error"].as_str().map(str::to_owned))
            .collect()
    }
}

#[tokio::test]
async fn warm_go_processes_lose_writes_to_one_file_without_a_lock() {
    if !WarmSharedFile::go_usable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WarmSharedFile::handler(root.path());
    let supervisor = WarmSharedFile::warm();
    let answers = WarmSharedFile::many(&supervisor, &source, "plain").await;
    assert!(WarmSharedFile::processes(&answers) >= 3, "{answers:?}");
    let count = WarmSharedFile::count(root.path());
    assert!(
        count < WarmSharedFile::REQUESTS as u64,
        "no write was lost: {count}"
    );
}

#[tokio::test]
async fn a_named_lock_keeps_every_write_across_warm_go_processes() {
    if !WarmSharedFile::go_usable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WarmSharedFile::handler(root.path());
    let supervisor = WarmSharedFile::warm();
    let answers = WarmSharedFile::many(&supervisor, &source, "locked").await;
    assert!(WarmSharedFile::processes(&answers) >= 3, "{answers:?}");
    assert_eq!(WarmSharedFile::errors(&answers), Vec::<String>::new());
    assert_eq!(
        WarmSharedFile::count(root.path()),
        WarmSharedFile::REQUESTS as u64
    );
}

#[tokio::test]
async fn a_handler_that_dies_holding_the_lock_frees_it_at_once() {
    if !WarmSharedFile::go_usable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WarmSharedFile::handler(root.path());
    let supervisor = WarmSharedFile::warm();
    let died = supervisor
        .invoke(
            &source,
            &WarmSharedFile::request("tally_die", "die-holding"),
            &HandlerCancellation::default(),
        )
        .await;
    assert!(died.is_err(), "the handler process exited");
    let started = Instant::now();
    let answer =
        WarmSharedFile::answer(&supervisor, &source, String::from("tally_after"), "locked").await;
    assert!(answer.get("error").is_none(), "{answer}");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(WarmSharedFile::count(root.path()), 1);
}
