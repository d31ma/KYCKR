#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use std::net::Ipv4Addr;
use std::path::Path;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

struct NotesProject;

impl NotesProject {
    const PROGRAM: &'static str = "python3";
    const VERSION_FLAG: &'static str = "--version";
    const FILES: [(&'static str, &'static str); 4] = [
        (
            "server/models/Note.py",
            "from dataclasses import dataclass\n\n\n@dataclass\nclass Note:\n    name: str\n",
        ),
        (
            "server/models/Problem.py",
            "from dataclasses import dataclass\n\n\n@dataclass\nclass Problem:\n    code: str\n    message: str\n",
        ),
        (
            "server/controllers/NotesController.py",
            r#"from models import Note


@request_route("/notes")
@public
class NotesController:
    @post_route
    def post_note(self, note: Note) -> Note:
        return note

    @post_route("/raw")
    def post_raw(self, request) -> str:
        return "read"
"#,
        ),
        (
            "server/controllers/NotesErrorHandler.py",
            r#"from models import Problem


@error_handler
class NotesErrorHandler:
    @handles_error
    def bad_request(self, error: RequestRejected) -> Problem:
        return Problem("invalid_request", f"{error.part}: {error.message}")
"#,
        ),
    ];
    const BYTES: &'static [u8] = b"{\"name\":\"Zo\xeb\"}";
    const REFUSED: &'static str = "HTTP/1.1 400";
    const PARTS: &'static str = "\r\n\r\n";

    fn python_is_available() -> bool {
        let answers = ProgramProbe::answers(Self::PROGRAM, Self::VERSION_FLAG);
        Toolchain::checked(Self::PROGRAM, answers)
    }

    fn write(root: &Path) {
        for (name, text) in Self::FILES {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("create folder");
            std::fs::write(path, text).expect("write file");
        }
    }

    fn request(path: &str) -> Vec<u8> {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            Self::BYTES.len()
        );
        let mut bytes = BackendServer::with_secret(&head).into_bytes();
        bytes.extend_from_slice(Self::BYTES);
        bytes
    }

    async fn answer(server: &BackendServer, path: &str) -> String {
        let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port()))
            .await
            .expect("connect");
        socket
            .write_all(&Self::request(path))
            .await
            .expect("request");
        let mut answer = Vec::new();
        socket.read_to_end(&mut answer).await.expect("answer");
        String::from_utf8(answer).expect("text answer")
    }

    fn assert_shaped(answer: &str) {
        let (head, body) = answer.split_once(Self::PARTS).expect("HTTP answer");
        assert!(head.starts_with(Self::REFUSED), "{answer}");
        let problem: serde_json::Value = serde_json::from_str(body).expect("JSON answer");
        assert_eq!(problem["code"], "invalid_request", "{answer}");
        let message = problem["message"].as_str().expect("message");
        assert!(message.starts_with("body: "), "{answer}");
    }
}

#[tokio::test]
async fn an_error_handler_shapes_the_answer_to_a_body_that_is_not_utf8() {
    if !NotesProject::python_is_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    NotesProject::write(root.path());
    let server = BackendServer::start(root.path(), ServerKind::Development).await;
    let typed = NotesProject::answer(&server, "/notes").await;
    let raw = NotesProject::answer(&server, "/notes/raw").await;
    server.stop().await;
    NotesProject::assert_shaped(&typed);
    NotesProject::assert_shaped(&raw);
}
