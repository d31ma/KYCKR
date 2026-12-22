#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::fs;
use std::net::{Ipv4Addr, TcpListener};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

struct CallerProject;

impl CallerProject {
    const CONTROLLER: &str = r"
@RequestRoute('/notes')
@Public
export class NotesController {
  @GetRoute
  getNotes() {
    return { notes: 'listed' }
  }

  @PostRoute
  postNote() {
    return { notes: 'added' }
  }
}
";
    const REFUSED: &str = "HTTP/1.1 400";
    const ANSWERED: &str = "HTTP/1.1 200";
    const CODE: &str = "KY2238";
    const BAD_VALUE: &[u8] = b"X-Caller-Name: Zo\xebx\r\n";
    const GOOD_VALUE: &[u8] = "X-Caller-Name: Zo\u{eb}x\r\n".as_bytes();

    fn create() -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        let path = project.path().join("server/controllers/NotesController.js");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, Self::CONTROLLER).expect("file");
        project
    }

    async fn start() -> (tempfile::TempDir, BackendServer) {
        let project = Self::create();
        let server = BackendServer::start(project.path(), ServerKind::Development).await;
        (project, server)
    }

    async fn start_with_group(port: u16) -> (tempfile::TempDir, BackendServer) {
        let project = Self::create();
        let application = format!(
            r#"{{"listeners":{{"notes":{{"port":{port},"controllers":["NotesController"],"hosts":["notes.example.test"]}}}}}}"#
        );
        fs::write(project.path().join("server/application.json"), application).expect("file");
        let server = BackendServer::start(project.path(), ServerKind::Development).await;
        (project, server)
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listener");
        listener.local_addr().expect("address").port()
    }

    fn request(start: &str, extra: &[u8], header: &[u8]) -> Vec<u8> {
        let head = BackendServer::with_secret(&format!("{start}\r\nHost: 127.0.0.1\r\n"));
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(extra);
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(b"Content-Length: 0\r\nConnection: close\r\n\r\n");
        bytes
    }

    async fn send(server: &BackendServer, bytes: &[u8]) -> String {
        Self::send_to(server.port(), bytes).await
    }

    async fn send_to(port: u16, bytes: &[u8]) -> String {
        let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .expect("connect");
        socket.write_all(bytes).await.expect("request");
        let mut response = Vec::new();
        socket.read_to_end(&mut response).await.expect("response");
        String::from_utf8_lossy(&response).into_owned()
    }

    fn assert_refused(answer: &str) {
        assert!(answer.starts_with(Self::REFUSED), "{answer}");
        assert!(answer.contains(Self::CODE), "{answer}");
        assert!(!answer.contains("Zo"), "{answer}");
    }
}

#[tokio::test]
async fn a_route_call_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request("GET /notes HTTP/1.1", b"", CallerProject::BAD_VALUE);
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_post_route_call_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request("POST /notes HTTP/1.1", b"", CallerProject::BAD_VALUE);
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_socket_upgrade_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let upgrade: &[u8] = b"Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n";
    let request = CallerProject::request("GET /notes HTTP/1.1", upgrade, CallerProject::BAD_VALUE);
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_job_list_call_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request("GET /.yckr/jobs HTTP/1.1", b"", CallerProject::BAD_VALUE);
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_topic_stream_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request(
        "GET /.tachyon/topics/notes HTTP/1.1",
        b"",
        CallerProject::BAD_VALUE,
    );
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_second_listener_call_with_a_header_value_that_is_not_utf8_is_refused_with_400() {
    let port = CallerProject::free_port();
    let (_project, server) = CallerProject::start_with_group(port).await;
    let request = CallerProject::request("GET /notes HTTP/1.1", b"", CallerProject::BAD_VALUE);
    CallerProject::assert_refused(&CallerProject::send_to(port, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_second_listener_call_with_a_utf8_header_value_is_answered() {
    let port = CallerProject::free_port();
    let (_project, server) = CallerProject::start_with_group(port).await;
    let request = CallerProject::request("GET /notes HTTP/1.1", b"", CallerProject::GOOD_VALUE);
    let answer = CallerProject::send_to(port, &request).await;
    assert!(answer.starts_with(CallerProject::ANSWERED), "{answer}");
    server.stop().await;
}

#[tokio::test]
async fn a_duplicated_header_with_one_value_that_is_not_utf8_is_refused_with_400() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request(
        "GET /notes HTTP/1.1",
        b"X-Caller-Name: Ann\r\n",
        CallerProject::BAD_VALUE,
    );
    CallerProject::assert_refused(&CallerProject::send(&server, &request).await);
    server.stop().await;
}

#[tokio::test]
async fn a_route_call_with_a_utf8_header_value_is_answered() {
    let (_project, server) = CallerProject::start().await;
    let request = CallerProject::request("GET /notes HTTP/1.1", b"", CallerProject::GOOD_VALUE);
    let answer = CallerProject::send(&server, &request).await;
    assert!(answer.starts_with(CallerProject::ANSWERED), "{answer}");
    server.stop().await;
}
