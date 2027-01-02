#![allow(clippy::expect_used)]

use super::outgoing_loopback::LoopbackProbe;
use kyckr::ServerKind;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{UnixListener, UnixStream};

struct LocalSocketProbe {
    _folder: tempfile::TempDir,
    path: PathBuf,
    connections: Arc<AtomicUsize>,
}

impl LocalSocketProbe {
    const PATH_MARK: &str = "SOCKET_PATH";
    const REACHED: &str = "reached-directly";
    const TYPESCRIPT_FILE: &str = "ProbeController.ts";
    const TYPESCRIPT_CALL: &str = r"@RequestRoute('/probe')
@Public
class ProbeController {
  @GetRoute
  async get(): Promise<string> {
    const command = { operation: 'localSocket', name: 'engine', line: 'ping' }
    const answer = await new DataSource().command(command)
    return answer.line ?? `refused ${answer.refused}`
  }
}
";
    const TYPESCRIPT_OPEN: &str = r"import * as net from 'node:net'

@RequestRoute('/probe')
@Public
class ProbeController {
  @GetRoute
  async get(): Promise<string> {
    return await new Promise<string>((resolve) => {
      const socket = net.connect('SOCKET_PATH')
      socket.once('connect', () => { socket.destroy(); resolve('reached-directly') })
      socket.once('error', (error: NodeJS.ErrnoException) => resolve(`refused ${error.code}`))
    })
  }
}
";
    const GO_CALL: &str = r#"import (
	"fmt"
)

// @RequestRoute("/probe")
// @Public
type ProbeController struct {
}

// @GetRoute
func (controller *ProbeController) GetProbe() string {
	command := map[string]any{"operation": "localSocket", "name": "engine", "line": "ping"}
	answer, err := DataSource{}.Command(command)
	if err != nil {
		return "failed " + err.Error()
	}
	return fmt.Sprint(answer)
}
"#;

    fn listening() -> Self {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("e.sock");
        let listener = UnixListener::bind(&path).expect("socket");
        let connections = Arc::new(AtomicUsize::new(0));
        tokio::spawn(Self::serve(listener, Arc::clone(&connections)));
        Self {
            _folder: folder,
            path,
            connections,
        }
    }

    async fn serve(listener: UnixListener, connections: Arc<AtomicUsize>) {
        while let Ok((stream, _)) = listener.accept().await {
            connections.fetch_add(1, Ordering::SeqCst);
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            let _read = stream.read_line(&mut line).await;
            let reply = format!("reply to {}\n", line.trim_end());
            let _written = stream.write_all(reply.as_bytes()).await;
        }
    }

    fn application(&self) -> String {
        json!({
            "cohesion": {"check": false},
            "outgoing": {"sockets": {"engine": {"path": self.path}}},
        })
        .to_string()
    }

    fn runs(program: &str) -> bool {
        let found = LoopbackProbe::available(program);
        crate::support::toolchain::Toolchain::checked(program, found)
    }

    async fn answer(&self, file: &str, source: &str) -> String {
        let kind = ServerKind::Development;
        LoopbackProbe::answer_with(file, source, &self.application(), "unused", kind).await
    }

    fn count(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

#[tokio::test]
async fn a_handler_gets_the_reply_line() {
    if !LocalSocketProbe::runs("node") {
        return;
    }
    let probe = LocalSocketProbe::listening();
    let answer = probe
        .answer(
            LocalSocketProbe::TYPESCRIPT_FILE,
            LocalSocketProbe::TYPESCRIPT_CALL,
        )
        .await;
    assert!(answer.contains("200 OK"), "{answer}");
    assert!(answer.contains("reply to ping"), "{answer}");
    assert_eq!(probe.count(), 1);
}

#[tokio::test]
async fn a_go_handler_gets_the_reply_line() {
    if !LocalSocketProbe::runs("go") {
        return;
    }
    let probe = LocalSocketProbe::listening();
    let answer = probe
        .answer("ProbeController.go", LocalSocketProbe::GO_CALL)
        .await;
    assert!(answer.contains("200 OK"), "{answer}");
    assert!(answer.contains("map[line:reply to ping]"), "{answer}");
    assert_eq!(probe.count(), 1);
}

#[tokio::test]
async fn a_handler_learns_that_the_service_is_gone() {
    if !LocalSocketProbe::runs("node") {
        return;
    }
    let probe = LocalSocketProbe::listening();
    std::fs::remove_file(&probe.path).expect("remove the socket");
    let answer = probe
        .answer(
            LocalSocketProbe::TYPESCRIPT_FILE,
            LocalSocketProbe::TYPESCRIPT_CALL,
        )
        .await;
    assert!(answer.contains("200 OK"), "{answer}");
    assert!(answer.contains("refused unanswered"), "{answer}");
    assert_eq!(probe.count(), 0);
}

#[tokio::test]
async fn direct_socket_open_is_still_refused() {
    if !LocalSocketProbe::runs("node") {
        return;
    }
    let probe = LocalSocketProbe::listening();
    let path = probe.path.to_str().expect("UTF-8 path");
    let source = LocalSocketProbe::TYPESCRIPT_OPEN.replace(LocalSocketProbe::PATH_MARK, path);
    let file = LocalSocketProbe::TYPESCRIPT_FILE;
    if let Some(refusal) = LoopbackProbe::production_refusal(file, &source).await {
        assert_ne!(std::env::consts::OS, "macos", "{refusal}");
        assert!(refusal.contains("KY2113"), "{refusal}");
        return;
    }
    drop(UnixStream::connect(&probe.path).await.expect("listening"));
    let answer = probe.answer(file, &source).await;
    assert!(answer.contains("200 OK"), "{answer}");
    let refused = ["refused EPERM", "refused EACCES"].map(|text| answer.contains(text));
    assert!(refused.contains(&true), "{answer}");
    assert!(!answer.contains(LocalSocketProbe::REACHED), "{answer}");
    assert_eq!(probe.count(), 1, "only the connection of this test");
}
