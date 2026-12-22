#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct GoStreamResume;

struct Connection {
    text: String,
}

impl GoStreamResume {
    const LAST_NUMBER: u64 = 12;
    const MOST_CONNECTIONS: usize = 10;
    const FILES: [(&str, &str); 4] = [
        ("client/pages/tac.html", "<main><h1>Feed</h1></main>"),
        (
            "server/models/FeedItem.go",
            "type FeedItem struct {\n\tNumber uint64 `json:\"number\"`\n}\n",
        ),
        (
            "server/controllers/FeedController.go",
            "import (\n\t\"iter\"\n\t\"net/http\"\n\t\"strconv\"\n\t\"time\"\n)\n\n// @RequestRoute(\"/feed\")\n// @Public\ntype FeedController struct{}\n\n// @StreamRoute\nfunc (controller *FeedController) StreamFeed(request *http.Request) iter.Seq[FeedItem] {\n\tlast, _ := strconv.ParseUint(request.Header.Get(\"Last-Event-ID\"), 10, 64)\n\treturn controller.after(last)\n}\n\nfunc (controller *FeedController) lastNumber() uint64 {\n\treturn 12\n}\n\nfunc (controller *FeedController) after(last uint64) iter.Seq[FeedItem] {\n\treturn func(yield func(FeedItem) bool) {\n\t\tfor number := last + 1; number <= controller.lastNumber(); number++ {\n\t\t\tif !yield(FeedItem{Number: number}) {\n\t\t\t\treturn\n\t\t\t}\n\t\t\ttime.Sleep(250 * time.Millisecond)\n\t\t}\n\t}\n}\n",
        ),
        (
            "server/application.json",
            "{\"handlers\":{\"deadlineseconds\":1}}",
        ),
    ];

    fn go_available() -> bool {
        let found = Command::new("go")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        crate::support::toolchain::Toolchain::checked("go", found)
    }

    fn project() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, text) in Self::FILES {
            let path = root.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, text).expect("source");
        }
        root
    }

    async fn serve(root: &Path) -> (u16, tokio::sync::oneshot::Sender<()>) {
        let server = BackendServer::bind(root, ServerKind::Development)
            .await
            .unwrap_or_else(|failure| panic!("{failure}"));
        let port = server.address().port();
        let (stop, shutdown) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let _served = server
                .run_until(async {
                    let _stopped = shutdown.await;
                })
                .await;
        });
        (port, stop)
    }

    async fn connect(port: u16, last_event_id: Option<&str>) -> Connection {
        Self::connect_to(port, "/feed", last_event_id).await
    }

    async fn connect_to(port: u16, path: &str, last_event_id: Option<&str>) -> Connection {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let resume = last_event_id
            .map(|id| format!("Last-Event-ID: {id}\r\n"))
            .unwrap_or_default();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\n{resume}Connection: close\r\n\r\n"
        );
        stream
            .write_all(BackendServer::with_secret(&request).as_bytes())
            .await
            .expect("request");
        let mut response = Vec::new();
        tokio::time::timeout(Duration::from_mins(1), stream.read_to_end(&mut response))
            .await
            .expect("the connection ends")
            .expect("read");
        Connection {
            text: String::from_utf8_lossy(&response).into_owned(),
        }
    }
}

impl Connection {
    fn ids(&self) -> Vec<String> {
        self.text
            .lines()
            .filter_map(|line| line.strip_prefix("id: "))
            .map(String::from)
            .collect()
    }

    fn numbers(&self) -> Vec<u64> {
        self.text
            .lines()
            .filter_map(|line| line.strip_prefix("data: {\"number\":"))
            .filter_map(|rest| rest.strip_suffix('}'))
            .map(|number| number.parse().expect("number"))
            .collect()
    }

    fn finished(&self) -> bool {
        self.text.contains("event: end\n")
    }
}

#[tokio::test]
async fn a_go_stream_cut_at_the_deadline_resumes_after_the_last_event_id() {
    if !GoStreamResume::go_available() {
        eprintln!("skipping: go is unavailable");
        return;
    }
    let root = GoStreamResume::project();
    let (port, stop) = GoStreamResume::serve(root.path()).await;
    let mut numbers = Vec::new();
    let mut ids = Vec::new();
    let mut last_event_id: Option<String> = None;
    let mut connections = Vec::new();
    for _ in 0..GoStreamResume::MOST_CONNECTIONS {
        let connection = GoStreamResume::connect(port, last_event_id.as_deref()).await;
        assert!(connection.text.contains("retry: "), "{}", connection.text);
        assert!(
            !connection.text.contains("event: error"),
            "{}",
            connection.text
        );
        numbers.extend(connection.numbers());
        ids.extend(connection.ids());
        last_event_id = ids.last().cloned();
        let finished = connection.finished();
        connections.push(connection);
        if finished {
            break;
        }
    }
    let expected: Vec<u64> = (1..=GoStreamResume::LAST_NUMBER).collect();
    let expected_ids: Vec<String> = expected.iter().map(u64::to_string).collect();
    assert_eq!(numbers, expected, "{}", connections.len());
    assert_eq!(ids, expected_ids);
    assert!(
        connections.len() > 1,
        "the deadline cut the first connection"
    );
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_go_stream_resumes_from_the_query_value_and_the_header_wins_over_it() {
    if !GoStreamResume::go_available() {
        eprintln!("skipping: go is unavailable");
        return;
    }
    let root = GoStreamResume::project();
    let (port, stop) = GoStreamResume::serve(root.path()).await;
    let from_query = GoStreamResume::connect_to(port, "/feed?lastEventId=10", None).await;
    assert_eq!(from_query.ids(), ["11", "12"], "{}", from_query.text);
    assert_eq!(from_query.numbers(), [11, 12], "{}", from_query.text);
    assert!(from_query.finished(), "{}", from_query.text);
    let header_wins = GoStreamResume::connect_to(port, "/feed?lastEventId=3", Some("10")).await;
    assert_eq!(header_wins.ids(), ["11", "12"], "{}", header_wins.text);
    assert_eq!(header_wins.numbers(), [11, 12], "{}", header_wins.text);
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_go_stream_refuses_a_bad_last_event_id() {
    if !GoStreamResume::go_available() {
        eprintln!("skipping: go is unavailable");
        return;
    }
    let root = GoStreamResume::project();
    let (port, stop) = GoStreamResume::serve(root.path()).await;
    let bad_query = GoStreamResume::connect_to(port, "/feed?lastEventId=abc", None).await;
    assert!(
        bad_query.text.starts_with("HTTP/1.1 400"),
        "{}",
        bad_query.text
    );
    assert!(!bad_query.text.contains("abc"), "{}", bad_query.text);
    let bad_header = GoStreamResume::connect_to(port, "/feed", Some("-1")).await;
    assert!(
        bad_header.text.starts_with("HTTP/1.1 400"),
        "{}",
        bad_header.text
    );
    let _stopped = stop.send(());
}
