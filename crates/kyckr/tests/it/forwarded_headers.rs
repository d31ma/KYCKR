#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;

struct EchoProject;

impl EchoProject {
    const JAVASCRIPT: &str = r"
@RequestRoute('/echo')
@Public
export class EchoController {
  @GetRoute
  get(@FromHeader('x-forwarded-for') forwardedFor, @FromHeader('x-real-ip') realIp, @FromHeader('forwarded') forwarded) {
    return { forwardedFor, realIp, forwarded }
  }
}
";
    const GO: &str = "import \"net/http\"\n\n// @RequestRoute(\"/peer\")\n// @Public\ntype PeerController struct {\n}\n\n// @GetRoute\nfunc (controller *PeerController) GetPeer(request *http.Request) map[string]string {\n\treturn map[string]string{\"remote\": request.RemoteAddr, \"forwardedFor\": request.Header.Get(\"X-Forwarded-For\")}\n}\n";
    const FORWARDED: &str = "X-Forwarded-For: 203.0.113.9, 198.51.100.4\r\nX-Real-IP: 198.51.100.4\r\nForwarded: for=198.51.100.4;proto=https\r\n";

    fn write(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, contents).expect("file");
    }

    fn create(controller: &str, source: &str, application: &str) -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        Self::write(project.path(), controller, source);
        Self::write(project.path(), "server/application.json", application);
        project
    }

    async fn ask(project: &Path, path: &str, headers: &str) -> String {
        let raw =
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{headers}Connection: close\r\n\r\n");
        Self::send(project, &BackendServer::with_secret(&raw)).await
    }

    async fn ask_without_secret(project: &Path, path: &str) -> String {
        let raw = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        Self::send(project, &raw).await
    }

    async fn send(project: &Path, raw: &str) -> String {
        let server = BackendServer::bind(project, ServerKind::Development)
            .await
            .expect("bind");
        let port = server.address().port();
        let (stop, wait) = oneshot::channel::<()>();
        tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        stream.write_all(raw.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Duration::from_mins(2), stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        let _stopped = stop.send(());
        String::from_utf8_lossy(&answer).into_owned()
    }

    fn go_usable() -> bool {
        let found = crate::support::program_probe::ProgramProbe::answers("go", "version");
        crate::support::toolchain::Toolchain::checked("go", found)
    }
}

#[tokio::test]
async fn a_request_without_the_backend_secret_is_refused_with_403() {
    let project = EchoProject::create(
        "server/controllers/EchoController.js",
        EchoProject::JAVASCRIPT,
        "{}",
    );

    let answer = EchoProject::ask_without_secret(project.path(), "/echo").await;

    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(!answer.contains("forwardedFor"), "{answer}");
}

#[tokio::test]
async fn forwarded_headers_reach_a_handler_unchanged_behind_the_page_server() {
    let project = EchoProject::create(
        "server/controllers/EchoController.js",
        EchoProject::JAVASCRIPT,
        "{}",
    );

    let answer = EchoProject::ask(project.path(), "/echo", EchoProject::FORWARDED).await;

    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(
        answer.contains("\"forwardedFor\":\"203.0.113.9, 198.51.100.4\""),
        "{answer}"
    );
    assert!(answer.contains("\"realIp\":\"198.51.100.4\""), "{answer}");
    assert!(
        answer.contains("\"forwarded\":\"for=198.51.100.4;proto=https\""),
        "{answer}"
    );
}

#[tokio::test]
async fn a_go_handler_takes_its_remote_address_from_x_real_ip() {
    if !EchoProject::go_usable() {
        return;
    }
    let project = EchoProject::create(
        "server/controllers/PeerController.go",
        EchoProject::GO,
        "{}",
    );

    let answer = EchoProject::ask(project.path(), "/peer", EchoProject::FORWARDED).await;

    assert!(answer.contains("\"remote\":\"198.51.100.4:0\""), "{answer}");
    assert!(
        answer.contains("\"forwardedFor\":\"203.0.113.9, 198.51.100.4\""),
        "{answer}"
    );
}
