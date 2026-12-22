#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::fs;
use std::path::Path;

struct NotesProject;

impl NotesProject {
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

  @PutRoute
  putNote() {
    return { notes: 'replaced' }
  }

  @PatchRoute
  patchNote() {
    return { notes: 'changed' }
  }

  @DeleteRoute
  deleteNote() {
    return { notes: 'removed' }
  }
}
";
    const APPLICATION: &str = r#"{"server":{"origins":["https://partner.example.test"]}}"#;
    const HOST: &str = "notes.example.test:8080";
    const REFUSED: &str = "HTTP/1.1 403";
    const CODE: &str = "KY2237";

    fn create() -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        Self::write(
            project.path(),
            "server/controllers/NotesController.js",
            Self::CONTROLLER,
        );
        Self::write(project.path(), "server/application.json", Self::APPLICATION);
        project
    }

    fn write(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, contents).expect("file");
    }

    async fn start() -> (tempfile::TempDir, BackendServer) {
        let project = Self::create();
        let server = BackendServer::start(project.path(), ServerKind::Development).await;
        (project, server)
    }

    fn request(method: &str, headers: &str) -> String {
        format!(
            "{method} /notes HTTP/1.1\r\nHost: {}\r\n{headers}Content-Length: 0\r\nConnection: close\r\n\r\n",
            Self::HOST
        )
    }

    async fn send(server: &BackendServer, method: &str, headers: &str) -> String {
        server.exchange(&Self::request(method, headers)).await
    }

    fn assert_refused(answer: &str) {
        assert!(answer.starts_with(Self::REFUSED), "{answer}");
        assert!(answer.contains(Self::CODE), "{answer}");
        assert!(!answer.contains("\"notes\""), "{answer}");
    }

    fn assert_answered(answer: &str) {
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert!(answer.contains("\"notes\""), "{answer}");
    }
}

#[tokio::test]
async fn unsafe_methods_from_the_same_origin_or_without_an_origin_are_answered() {
    let (_project, server) = NotesProject::start().await;
    let same = "Origin: http://notes.example.test:8080\r\n";
    let mixed_case = "Origin: http://Notes.Example.TEST:8080\r\n";
    let trailing_dot = "Origin: http://notes.example.test.:8080\r\n";
    let behind_tls = "Origin: https://notes.example.test:8080\r\nX-Forwarded-Proto: https\r\n";

    NotesProject::assert_answered(&NotesProject::send(&server, "POST", same).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "PUT", same).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "PATCH", same).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "DELETE", same).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "POST", "").await);
    NotesProject::assert_answered(&NotesProject::send(&server, "POST", mixed_case).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "POST", trailing_dot).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "POST", behind_tls).await);
    server.stop().await;
}

#[tokio::test]
async fn unsafe_methods_from_another_site_are_refused_with_403() {
    let (_project, server) = NotesProject::start().await;
    let form_post = "Origin: https://attacker.example.test\r\nSec-Fetch-Site: cross-site\r\nContent-Type: application/x-www-form-urlencoded\r\n";
    let other_port = "Origin: http://notes.example.test:9090\r\n";
    let other_scheme = "Origin: https://notes.example.test:8080\r\n";
    let twice =
        "Origin: http://notes.example.test:8080\r\nOrigin: https://attacker.example.test\r\n";

    NotesProject::assert_refused(&NotesProject::send(&server, "POST", form_post).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "PUT", form_post).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "PATCH", form_post).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "DELETE", form_post).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "POST", other_port).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "POST", other_scheme).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "POST", twice).await);
    server.stop().await;
}

#[tokio::test]
async fn a_null_origin_is_answered_only_when_the_browser_says_same_origin() {
    let (_project, server) = NotesProject::start().await;
    let same_origin = "Origin: null\r\nSec-Fetch-Site: same-origin\r\n";
    let cross_site = "Origin: null\r\nSec-Fetch-Site: cross-site\r\n";
    let no_fetch_site = "Origin: null\r\n";

    NotesProject::assert_answered(&NotesProject::send(&server, "POST", same_origin).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "POST", cross_site).await);
    NotesProject::assert_refused(&NotesProject::send(&server, "POST", no_fetch_site).await);
    server.stop().await;
}

#[tokio::test]
async fn a_listed_origin_and_safe_methods_are_not_refused() {
    let (_project, server) = NotesProject::start().await;
    let listed = "Origin: https://partner.example.test\r\n";
    let other = "Origin: https://attacker.example.test\r\n";

    NotesProject::assert_answered(&NotesProject::send(&server, "POST", listed).await);
    NotesProject::assert_answered(&NotesProject::send(&server, "GET", other).await);
    let head = NotesProject::send(&server, "HEAD", other).await;
    assert!(!head.starts_with(NotesProject::REFUSED), "{head}");
    let options = NotesProject::send(&server, "OPTIONS", other).await;
    assert!(!options.starts_with(NotesProject::REFUSED), "{options}");
    server.stop().await;
}

#[tokio::test]
async fn a_refused_upload_is_answered_before_its_body_is_read() {
    let (_project, server) = NotesProject::start().await;
    let request = format!(
        "POST /notes HTTP/1.1\r\nHost: {}\r\nOrigin: https://attacker.example.test\r\nContent-Length: 1000000000\r\n\r\n",
        NotesProject::HOST
    );

    let answer = server.exchange(&request).await;

    NotesProject::assert_refused(&answer);
    server.stop().await;
}
