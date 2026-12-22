#![allow(clippy::expect_used)]

use super::{HandlerSupervisor, HandlerSupervisorOptions, JobOutcome, JobProcess};
use crate::handler::{HandlerCancellation, HandlerSource, YonIsolationPolicy};
use std::fs;
use std::time::Duration;
use tokio::time::Instant;
use yckr_contracts::{HandlerRequest, HttpMethod};

struct JobProcessTests;

impl JobProcessTests {
    const SLOW_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    await new Promise((resolve) => setTimeout(resolve, 2500))
    return { done: true }
  }
}
";

    const ENDLESS_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    await new Promise((resolve) => setTimeout(resolve, 60000))
    return { done: true }
  }
}
";

    #[cfg(unix)]
    const STUBBORN_JAVASCRIPT: &'static str = r"
import { spawn } from 'node:child_process'
import { writeFileSync } from 'node:fs'
export class Handler {
  static async POST(request) {
    process.on('SIGTERM', () => {})
    process.on('SIGINT', () => {})
    const child = spawn('sleep', ['60'], { stdio: 'ignore' })
    writeFileSync(await request.text(), String(child.pid))
    await new Promise((resolve) => setTimeout(resolve, 60000))
    return { done: true }
  }
}
";

    const INPUT_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    let ended = false
    process.stdin.on('end', () => { ended = true })
    await new Promise((resolve) => setTimeout(resolve, 1500))
    return { ended }
  }
}
";

    const SLOW_GO: &'static str = r#"package main

import (
	"io"
	"net/http"
	"strings"
	"time"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	time.Sleep(2500 * time.Millisecond)
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(`{"done":true}`))}
}
"#;

    const REPORTING_GO: &'static str = r#"package main

import (
	"io"
	"net/http"
	"strings"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	first := JobProgress{}.Report(3, 9, "bytes", "copying")
	second := JobProgress{}.Report(4, 9, "bytes", "copying")
	last := JobProgress{}.Report(9, 9, "bytes", "")
	answer := `{"failed":false}`
	if first != nil || second != nil || last != nil {
		answer = `{"failed":true}`
	}
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(answer))}
}
"#;

    const STOP_READING_GO: &'static str = r#"package main

import (
	"io"
	"net/http"
	"os"
	"strconv"
	"strings"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	progress := JobProgress{}
	input, failure := io.ReadAll(os.Stdin)
	ended := failure == nil && len(input) == 0
	open := progress.Context().Err() == nil && !progress.Stopped()
	answer := `{"open":` + strconv.FormatBool(open) + `,"ended":` + strconv.FormatBool(ended) + `}`
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(answer))}
}
"#;

    fn source(root: &tempfile::TempDir, extension: &str, contents: &str) -> HandlerSource {
        let relative = format!("server/workers/Mirror.{extension}");
        let path = root.path().join(&relative);
        fs::create_dir_all(path.parent().expect("worker folder")).expect("worker folder");
        fs::write(path, contents).expect("worker source");
        HandlerSource::discover(root.path(), &relative).expect("worker source is valid")
    }

    fn supervisor(places: usize) -> HandlerSupervisor {
        HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation: YonIsolationPolicy::Process,
            default_timeout: Duration::from_secs(1),
            max_concurrency: places,
            ..HandlerSupervisorOptions::default()
        })
        .expect("valid supervisor")
    }

    fn request(body: &str) -> HandlerRequest {
        let mut request = HandlerRequest::route("job-1", "/mirror", HttpMethod::Post);
        request.body = Some(yckr_contracts::HandlerBody {
            encoding: yckr_contracts::HandlerBodyEncoding::Utf8,
            data: String::from(body),
        });
        request
    }

    fn usable(program: &str, version: &str) -> bool {
        std::process::Command::new(program)
            .arg(version)
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn finished_body(outcome: &JobOutcome) -> serde_json::Value {
        let JobOutcome::Finished(response) = outcome else {
            panic!("the job must finish: {outcome:?}");
        };
        let body = response.body.as_ref().expect("job answer body");
        serde_json::from_str(&body.data).expect("job answer is JSON")
    }

    #[cfg(unix)]
    fn process_exists(pid: &str) -> bool {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[tokio::test]
async fn a_javascript_job_process_runs_longer_than_the_handler_deadline() {
    if !JobProcessTests::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "js", JobProcessTests::SLOW_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(20), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert_eq!(JobProcessTests::finished_body(&outcome)["done"], true);
}

#[tokio::test]
async fn a_go_job_process_runs_longer_than_the_handler_deadline() {
    if !JobProcessTests::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "go", JobProcessTests::SLOW_GO);
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert_eq!(JobProcessTests::finished_body(&outcome)["done"], true);
}

#[tokio::test]
async fn a_job_process_ends_at_its_own_longest_time() {
    if !JobProcessTests::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "js", JobProcessTests::ENDLESS_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(3), HandlerCancellation::default());
    let started = Instant::now();
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert!(matches!(outcome, JobOutcome::TimedOut), "{outcome:?}");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "{:?}",
        started.elapsed()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_stopped_job_process_ends_within_the_stop_grace_with_its_children() {
    if !JobProcessTests::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let pid_file = root.path().join("child.pid");
    let source = JobProcessTests::source(&root, "js", JobProcessTests::STUBBORN_JAVASCRIPT);
    let stop = HandlerCancellation::default();
    let job = JobProcess::new(Duration::from_mins(2), stop.clone());
    let stopper = stop.clone();
    let watched = pid_file.clone();
    tokio::spawn(async move {
        while !watched.exists() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        stopper.cancel();
    });
    let supervisor = JobProcessTests::supervisor(16);
    let request = JobProcessTests::request(&pid_file.to_string_lossy());
    let started = Instant::now();
    let outcome = job.run(&supervisor, &source, &request).await;
    let waited = started.elapsed();
    assert!(matches!(outcome, JobOutcome::Stopped), "{outcome:?}");
    assert!(waited < Duration::from_secs(15), "{waited:?}");
    let child = fs::read_to_string(&pid_file).expect("child pid");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !JobProcessTests::process_exists(&child),
        "child {child} still runs"
    );
}

#[tokio::test]
async fn a_running_job_process_takes_no_request_place() {
    if !JobProcessTests::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let endless = JobProcessTests::source(&root, "js", JobProcessTests::ENDLESS_JAVASCRIPT);
    let supervisor = JobProcessTests::supervisor(1);
    let stop = HandlerCancellation::default();
    let job = JobProcess::new(Duration::from_mins(1), stop.clone());
    let job_supervisor = supervisor.clone();
    let running = tokio::spawn(async move {
        job.run(&job_supervisor, &endless, &JobProcessTests::request(""))
            .await
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let quick_root = tempfile::tempdir().expect("project");
    let quick = JobProcessTests::source(
        &quick_root,
        "js",
        "export class Handler { static POST() { return { quick: true } } }",
    );
    let answered = tokio::time::timeout(
        Duration::from_secs(20),
        supervisor.invoke(
            &quick,
            &JobProcessTests::request(""),
            &HandlerCancellation::default(),
        ),
    )
    .await
    .expect("the request does not wait for the job")
    .expect("the request is answered");
    assert_eq!(answered.status, 200);
    stop.cancel();
    let outcome = running.await.expect("job task");
    assert!(matches!(outcome, JobOutcome::Stopped), "{outcome:?}");
}

#[tokio::test]
async fn a_job_process_keeps_its_input_open_until_it_ends() {
    if !JobProcessTests::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "js", JobProcessTests::INPUT_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(20), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert_eq!(JobProcessTests::finished_body(&outcome)["ended"], false);
}

#[tokio::test]
async fn a_go_job_reports_progress_to_the_file_the_server_names() {
    if !JobProcessTests::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "go", JobProcessTests::REPORTING_GO);
    let progress = root.path().join("progress.json");
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default())
        .with_progress_file(progress.clone());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert_eq!(JobProcessTests::finished_body(&outcome)["failed"], false);
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&progress).expect("progress file"))
            .expect("progress JSON");
    assert_eq!(
        written,
        serde_json::json!({"done": 9, "total": 9, "unit": "bytes"})
    );
}

#[tokio::test]
async fn a_go_report_outside_a_job_does_nothing() {
    if !JobProcessTests::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "go", JobProcessTests::REPORTING_GO);
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request(""),
        )
        .await;
    assert_eq!(JobProcessTests::finished_body(&outcome)["failed"], false);
    assert!(!root.path().join("progress.json").exists());
}

#[tokio::test]
async fn a_go_job_that_is_not_stopped_has_an_open_context_and_an_empty_input() {
    if !JobProcessTests::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "go", JobProcessTests::STOP_READING_GO);
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProcessTests::supervisor(16),
            &source,
            &JobProcessTests::request("{}"),
        )
        .await;
    assert_eq!(
        JobProcessTests::finished_body(&outcome),
        serde_json::json!({"open": true, "ended": true})
    );
}

#[tokio::test]
async fn a_go_handler_outside_a_job_has_a_context_that_is_not_stopped() {
    if !JobProcessTests::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProcessTests::source(&root, "go", JobProcessTests::STOP_READING_GO);
    let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
        isolation: YonIsolationPolicy::Process,
        default_timeout: Duration::from_mins(1),
        ..HandlerSupervisorOptions::default()
    })
    .expect("valid supervisor");
    let answer = supervisor
        .invoke(
            &source,
            &JobProcessTests::request("{}"),
            &HandlerCancellation::default(),
        )
        .await
        .expect("the request is answered");
    let outcome = JobOutcome::Finished(answer);
    assert_eq!(JobProcessTests::finished_body(&outcome)["open"], true);
}
