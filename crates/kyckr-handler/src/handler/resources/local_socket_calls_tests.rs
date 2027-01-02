#![allow(clippy::expect_used)]

use super::{LocalSocketCalls, LocalSocketRefusal};
use crate::handler::LocalSockets;
use crate::handler::process::HandlerCancellation;
use crate::handler::resources::{InvocationShares, ResourceAccess};
use serde_json::{Value, json};
use std::os::unix::net::{UnixDatagram, UnixListener};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::Instant;

struct LocalService {
    _folder: tempfile::TempDir,
    path: PathBuf,
}

impl LocalService {
    const NAME: &'static str = "engine";
    const LONGEST_ANSWER: usize = 1024 * 1024;
    const ANSWER_FRAME: usize = r#"{"line":""}"#.len();
    const TIME: Duration = Duration::from_secs(20);
    const SHORT_TIME: Duration = Duration::from_secs(1);

    fn absent() -> Self {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("e.sock");
        Self {
            _folder: folder,
            path,
        }
    }

    fn answering(reply: impl Into<Vec<u8>>) -> (Self, UnboundedReceiver<String>) {
        let service = Self::absent();
        let listener = UnixListener::bind(&service.path).expect("socket");
        listener.set_nonblocking(true).expect("nonblocking");
        let listener = tokio::net::UnixListener::from_std(listener).expect("listener");
        let (lines, received) = unbounded_channel();
        let reply = reply.into();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let mut stream = BufReader::new(stream);
                let mut line = String::new();
                stream.read_line(&mut line).await.expect("request line");
                lines.send(line).expect("received");
                let _written = stream.write_all(&reply).await;
            }
        });
        (service, received)
    }

    fn silent() -> (Self, UnboundedReceiver<()>) {
        let service = Self::absent();
        let listener = UnixListener::bind(&service.path).expect("socket");
        listener.set_nonblocking(true).expect("nonblocking");
        let listener = tokio::net::UnixListener::from_std(listener).expect("listener");
        let (calls, received) = unbounded_channel();
        tokio::spawn(async move {
            let mut open = Vec::new();
            while let Ok((stream, _)) = listener.accept().await {
                calls.send(()).expect("received");
                open.push(stream);
            }
        });
        (service, received)
    }

    fn calls_within(&self, time: Duration) -> LocalSocketCalls {
        let path = self.path.to_str().expect("UTF-8 path");
        let document = json!({"yon": {"outgoing": {"sockets": {Self::NAME: {"path": path}}}}});
        LocalSocketCalls::new(
            LocalSockets::from_document(&document).expect("declared"),
            String::from("request-1"),
            Instant::now() + time,
        )
    }

    fn command(line: &str) -> Value {
        json!({"operation": "localSocket", "name": Self::NAME, "line": line})
    }

    async fn ask(&self, line: &str) -> Value {
        let calls = self.calls_within(Self::TIME);
        let answer = calls.answer(&Self::command(line)).await;
        answer.expect("a whole command")
    }

    fn reply_of(length: usize) -> Vec<u8> {
        [vec![b'a'; length], vec![b'\n']].concat()
    }
}

#[tokio::test]
async fn the_service_gets_one_line_and_its_first_line_comes_back() {
    let (service, mut received) = LocalService::answering("pong\nmore\n");
    assert_eq!(service.ask("ping").await, json!({"line": "pong"}));
    assert_eq!(received.recv().await.as_deref(), Some("ping\n"));
}

#[tokio::test]
async fn a_name_that_is_not_declared_is_refused() {
    let (service, mut received) = LocalService::answering("pong\n");
    let calls = service.calls_within(LocalService::TIME);
    let command = json!({"name": "other", "line": "ping"});
    assert_eq!(
        calls.answer(&command).await,
        Some(json!({"refused": "undeclared"}))
    );
    assert!(received.try_recv().is_err());
}

#[tokio::test]
async fn a_socket_that_is_gone_does_not_answer() {
    let refused = json!({"refused": "unanswered"});
    let service = LocalService::absent();
    assert_eq!(service.ask("ping").await, refused, "no file");
    drop(UnixListener::bind(&service.path).expect("socket"));
    assert_eq!(service.ask("ping").await, refused, "no listener");
}

#[tokio::test]
async fn a_file_that_replaced_the_socket_gets_no_line() {
    let refused = Some(json!({"refused": "unanswered"}));
    let service = LocalService::absent();
    let calls = service.calls_within(LocalService::TIME);
    std::fs::write(&service.path, "text").expect("file");
    assert_eq!(calls.answer(&LocalService::command("ping")).await, refused);
    let text = std::fs::read_to_string(&service.path).expect("file");
    assert_eq!(text, "text");
}

#[tokio::test]
async fn a_link_that_replaced_the_socket_gets_no_line() {
    let (real, mut received) = LocalService::answering("pong\n");
    let service = LocalService::absent();
    let calls = service.calls_within(LocalService::TIME);
    std::os::unix::fs::symlink(&real.path, &service.path).expect("link");
    assert_eq!(
        calls.answer(&LocalService::command("ping")).await,
        Some(json!({"refused": "unanswered"}))
    );
    assert!(received.try_recv().is_err());
}

#[tokio::test]
async fn a_datagram_socket_does_not_answer() {
    let service = LocalService::absent();
    let _socket = UnixDatagram::bind(&service.path).expect("datagram socket");
    assert_eq!(service.ask("ping").await, json!({"refused": "unanswered"}));
}

#[tokio::test]
async fn a_reply_without_a_whole_text_line_does_not_answer() {
    for reply in [&b""[..], b"half", b"\xff\xfe\n"] {
        let (service, mut received) = LocalService::answering(reply);
        assert_eq!(
            service.ask("ping").await,
            json!({"refused": "unanswered"}),
            "{reply:?}"
        );
        assert_eq!(received.recv().await.as_deref(), Some("ping\n"));
        assert!(received.try_recv().is_err(), "sent once: {reply:?}");
    }
}

#[tokio::test]
async fn the_longest_reply_line_fits_in_one_answer() {
    let longest = LocalService::LONGEST_ANSWER - LocalService::ANSWER_FRAME;
    let (service, _received) = LocalService::answering(LocalService::reply_of(longest));
    let answer = service.ask("ping").await;
    assert_eq!(answer["line"].as_str().map(str::len), Some(longest));
}

#[tokio::test]
async fn a_reply_line_over_the_limit_is_too_long() {
    let over_answer = LocalService::LONGEST_ANSWER - LocalService::ANSWER_FRAME + 1;
    for length in [over_answer, LocalService::LONGEST_ANSWER] {
        let (service, _received) = LocalService::answering(LocalService::reply_of(length));
        let answer = service.ask("ping").await;
        assert_eq!(answer, json!({"refused": "tooLong"}), "{length}");
    }
}

#[tokio::test]
async fn a_service_that_never_answers_ends_at_the_time_limit() {
    let (service, mut received) = LocalService::silent();
    let started = Instant::now();
    let answer = service
        .calls_within(LocalService::SHORT_TIME)
        .answer(&LocalService::command("ping"))
        .await;
    assert_eq!(answer, Some(json!({"refused": "timedOut"})));
    assert!(started.elapsed() >= LocalService::SHORT_TIME);
    assert!(started.elapsed() < LocalService::TIME);
    let reached = tokio::time::timeout(LocalService::TIME, received.recv()).await;
    assert_eq!(reached, Ok(Some(())));
    assert!(received.try_recv().is_err(), "sent once");
}

#[tokio::test]
async fn a_command_without_one_whole_line_is_not_sent() {
    let (service, mut received) = LocalService::answering("pong\n");
    let calls = service.calls_within(LocalService::TIME);
    for command in [
        json!({"name": "engine"}),
        json!({"line": "ping"}),
        json!({"name": "engine", "line": 7}),
        json!({"name": "engine", "line": "ping\nping"}),
        json!({"name": "engine", "line": "ping\r"}),
    ] {
        assert_eq!(calls.answer(&command).await, None, "{command}");
    }
    assert!(received.try_recv().is_err());
}

#[test]
fn the_log_line_has_the_name_and_the_reason_only() {
    let service = LocalService::absent();
    let calls = service.calls_within(LocalService::TIME);
    let event = calls.failed_event(&"n".repeat(99), LocalSocketRefusal::TooLong);
    let expected = json!({
        "event": "handler.local_socket_failed",
        "request_id": "request-1",
        "name": "n".repeat(32),
        "reason": "tooLong",
    });
    assert_eq!(event, expected);
}

#[tokio::test]
async fn the_resource_endpoint_forwards_the_line() {
    let (service, _received) = LocalService::answering("pong\n");
    let shares = InvocationShares {
        sockets: Some(service.calls_within(LocalService::TIME)),
        ..InvocationShares::default()
    };
    assert!(!shares.is_empty());
    let deadline = Instant::now() + LocalService::TIME;
    let stop = HandlerCancellation::default();
    let access = ResourceAccess::bind(None, None, None, shares, stop, deadline, None)
        .await
        .expect("access");
    let resources = access.handler_resources();
    let host = resources
        .endpoint
        .trim_start_matches("http://")
        .trim_end_matches('/');
    let body = LocalService::command("ping").to_string();
    let request = format!(
        "POST / HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        resources.token,
        body.len()
    );
    let mut stream = TcpStream::connect(host).await.expect("endpoint");
    stream.write_all(request.as_bytes()).await.expect("request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.expect("answer");
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert!(answer.ends_with(r#"{"line":"pong"}"#), "{answer}");
}

#[test]
fn without_a_declared_socket_there_is_nothing_to_share() {
    let calls = LocalSocketCalls::new(
        LocalSockets::default(),
        String::from("request-1"),
        Instant::now(),
    );
    let shares = InvocationShares {
        sockets: Some(calls),
        ..InvocationShares::default()
    };
    assert!(shares.is_empty());
}
