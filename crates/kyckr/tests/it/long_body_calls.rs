#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

struct LongCallProject {
    root: tempfile::TempDir,
    folder: tempfile::TempDir,
}

struct RunningServer {
    port: u16,
    stop: oneshot::Sender<()>,
    running: JoinHandle<()>,
}

impl RunningServer {
    async fn connect(&self) -> TcpStream {
        TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("connect")
    }

    async fn exchange(&self, request: &[u8]) -> String {
        let mut stream = self.connect().await;
        stream.write_all(request).await.expect("request");
        Self::answer(&mut stream).await
    }

    async fn answer(stream: &mut TcpStream) -> String {
        let mut answer = Vec::new();
        let limit = Duration::from_secs(LongCallProject::ANSWER_SECONDS);
        let _ = tokio::time::timeout(limit, stream.read_to_end(&mut answer))
            .await
            .expect("the server answers in time");
        String::from_utf8_lossy(&answer).into_owned()
    }

    async fn finish(self) {
        let _ = self.stop.send(());
        let _ = self.running.await;
    }
}

impl LongCallProject {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const ANSWER_SECONDS: u64 = 60;
    const NORMAL_SECONDS: u64 = 3;
    const HANDLER_MILLISECONDS: u64 = 5000;
    const LONG_SECONDS: u64 = 40;
    const MAX_BYTES: u64 = 4096;
    const OPEN_KEY: &'static str = "x-key: open\r\n";
    const LONG_PATH: &'static str = "/files/{name}/long";
    const LONG_REQUEST: &'static str = "/files/one/long";
    const NORMAL_REQUEST: &'static str = "/files/one/normal";
    const READER: (&'static str, &'static str) =
        ("server/roles/Reader.js", "export default class Reader {}\n");
    const IDENTITY: (&'static str, &'static str) = (
        "server/controllers/AppIdentityProvider.js",
        "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key !== 'open') {\n      return null\n    }\n    return { user: 'reader', roles: ['Reader'] }\n  }\n}\n",
    );
    const FILES: (&'static str, &'static str) = (
        "server/controllers/FileController.js",
        "@RequestRoute(\"/files/{name}\")\n@Allow(Reader)\nexport class FileController {\n  static #FILE_SYSTEM = process.getBuiltinModule('node:fs')\n\n  static async #slow(mark, wait) {\n    FileController.#FILE_SYSTEM.writeFileSync(mark, 'started')\n    await new Promise((resolve) => setTimeout(resolve, Number(wait)))\n    return { stored: true }\n  }\n\n  @PostRoute(\"/long\")\n  async postLong(@FromPath name, @FromBodyFile file, @FromHeader(\"x-mark\") mark, @FromHeader(\"x-wait\") wait) {\n    return await FileController.#slow(mark, wait)\n  }\n\n  @PostRoute(\"/normal\")\n  async postNormal(@FromPath name, @FromBodyFile file, @FromHeader(\"x-mark\") mark, @FromHeader(\"x-wait\") wait) {\n    return await FileController.#slow(mark, wait)\n  }\n\n  @PostRoute(\"/tree/{key...}\")\n  postTree(@FromPath name, @FromPath key, @FromBodyFile file) {\n    return { key }\n  }\n\n  @PostRoute(\"/plain\")\n  postPlain(@FromPath name) {\n    return { name }\n  }\n}\n",
    );
    const PLAIN: (&'static str, &'static str) = (
        "server/controllers/PlainController.js",
        "@RequestRoute(\"/plain\")\nexport class PlainController {\n  @Public\n  @PostRoute\n  postPlain() {\n    return { plain: true }\n  }\n}\n",
    );

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn create(files: &[(&str, &str)], long_calls: &Value) -> Self {
        let project = Self {
            root: tempfile::tempdir().expect("project"),
            folder: tempfile::tempdir().expect("body folder"),
        };
        for (relative, source) in files {
            let path = project.root.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
        let application = json!({
            "handlers": {
                "deadlineseconds": Self::NORMAL_SECONDS,
                "bodyfile": {
                    "folder": project.folder.path(),
                    "maxbytes": Self::MAX_BYTES,
                    "longcalls": long_calls,
                },
            }
        });
        std::fs::write(
            project.root.path().join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
        project
    }

    fn with_calls(long_calls: &Value) -> Self {
        Self::create(&[Self::READER, Self::IDENTITY, Self::FILES], long_calls)
    }

    fn standard() -> Self {
        Self::with_calls(&json!([Self::call(Self::LONG_PATH, Self::LONG_SECONDS)]))
    }

    fn call(path: &str, seconds: u64) -> Value {
        json!({ "method": "POST", "path": path, "mostseconds": seconds })
    }

    fn mark(&self) -> PathBuf {
        self.root.path().join("handler-started")
    }

    fn head(&self, path: &str, key: &str, length: u64) -> Vec<u8> {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\n{key}x-mark: {}\r\nx-wait: {}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n",
            self.mark().display(),
            Self::HANDLER_MILLISECONDS
        );
        BackendServer::with_secret(&head).into_bytes()
    }

    fn whole_request(&self, path: &str) -> Vec<u8> {
        let mut request = self.head(path, Self::OPEN_KEY, 4);
        request.extend_from_slice(b"data");
        request
    }

    async fn start(&self) -> RunningServer {
        let server = BackendServer::bind(self.root.path(), ServerKind::Development)
            .await
            .expect("bind");
        let port = server.address().port();
        let (stop, stopped) = oneshot::channel::<()>();
        let running = tokio::spawn(async move {
            let _ = server
                .run_until(async {
                    let _ = stopped.await;
                })
                .await;
        });
        RunningServer {
            port,
            stop,
            running,
        }
    }

    async fn refusal(&self) -> String {
        BackendServer::bind(self.root.path(), ServerKind::Development)
            .await
            .map(|_| ())
            .expect_err("refused")
            .to_string()
    }

    async fn refused_calls(long_calls: &Value) -> String {
        let refusal = Self::with_calls(long_calls).refusal().await;
        assert!(refusal.contains("KY2210"), "{refusal}");
        assert!(refusal.contains("handlers.bodyfile.longcalls"), "{refusal}");
        refusal
    }

    fn body_files(&self) -> usize {
        std::fs::read_dir(self.folder.path())
            .expect("folder")
            .filter_map(Result::ok)
            .filter(|run| run.path().is_dir())
            .flat_map(|run| std::fs::read_dir(run.path()).expect("run folder"))
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() != "lock")
            .count()
    }
}

#[tokio::test]
async fn a_long_call_route_finishes_after_the_normal_limit() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::standard();
    let server = project.start().await;
    let answer = server
        .exchange(&project.whole_request(LongCallProject::LONG_REQUEST))
        .await;
    server.finish().await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(project.body_files(), 0);
}

#[tokio::test]
async fn a_body_file_route_without_an_entry_stops_at_the_normal_limit() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::standard();
    let server = project.start().await;
    let answer = server
        .exchange(&project.whole_request(LongCallProject::NORMAL_REQUEST))
        .await;
    server.finish().await;
    assert!(answer.starts_with("HTTP/1.1 504"), "{answer}");
}

#[tokio::test]
async fn a_long_call_still_stops_at_its_own_limit() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::with_calls(&json!([LongCallProject::call(
        LongCallProject::LONG_PATH,
        1
    )]));
    let server = project.start().await;
    let started = Instant::now();
    let answer = server
        .exchange(&project.whole_request(LongCallProject::LONG_REQUEST))
        .await;
    let waited = started.elapsed();
    server.finish().await;
    assert!(answer.starts_with("HTTP/1.1 504"), "{answer}");
    assert!(waited < Duration::from_secs(LongCallProject::NORMAL_SECONDS));
}

#[tokio::test]
async fn a_slow_sender_holds_no_handler_and_uses_none_of_the_handler_time() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::standard();
    let server = project.start().await;
    let mut stream = server.connect().await;
    let head = project.head(
        LongCallProject::NORMAL_REQUEST,
        LongCallProject::OPEN_KEY,
        2048,
    );
    let quick = String::from_utf8(head)
        .expect("head")
        .replace("x-wait: 5000", "x-wait: 0");
    stream.write_all(quick.as_bytes()).await.expect("head");
    stream.write_all(&[b'x'; 1024]).await.expect("first half");
    tokio::time::sleep(Duration::from_secs(LongCallProject::NORMAL_SECONDS + 1)).await;
    let started_early = project.mark().exists();
    let stored = project.body_files();
    stream.write_all(&[b'x'; 1024]).await.expect("second half");
    let answer = RunningServer::answer(&mut stream).await;
    server.finish().await;
    assert!(!started_early, "the handler started before the body ended");
    assert_eq!(stored, 1);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(project.mark().exists());
}

#[tokio::test]
async fn a_caller_without_the_role_is_refused_before_the_body_is_sent() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::standard();
    let server = project.start().await;
    let head = project.head(LongCallProject::LONG_REQUEST, "", 2048);
    let answer = server.exchange(&head).await;
    server.finish().await;
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    assert_eq!(project.body_files(), 0);
    assert!(!project.mark().exists());
}

#[tokio::test]
async fn a_body_that_is_too_large_is_refused_before_it_is_sent() {
    if !LongCallProject::node_is_available() {
        return;
    }
    let project = LongCallProject::standard();
    let server = project.start().await;
    let head = project.head(
        LongCallProject::LONG_REQUEST,
        LongCallProject::OPEN_KEY,
        LongCallProject::MAX_BYTES + 1,
    );
    let answer = server.exchange(&head).await;
    server.finish().await;
    assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
    assert_eq!(project.body_files(), 0);
    assert!(!project.mark().exists());
}

#[tokio::test]
async fn more_than_one_day_is_refused_at_start() {
    let refusal = LongCallProject::refused_calls(&json!([LongCallProject::call(
        LongCallProject::LONG_PATH,
        86_401
    )]))
    .await;
    assert!(refusal.contains("from 1 to 86400"), "{refusal}");
}

#[tokio::test]
async fn an_entry_for_a_route_without_a_body_file_is_refused_at_start() {
    let refusal =
        LongCallProject::refused_calls(&json!([LongCallProject::call("/files/{name}/plain", 60)]))
            .await;
    assert!(refusal.contains("POST /files/{name}/plain"), "{refusal}");
    assert!(refusal.contains("POST /files/{name}/long"), "{refusal}");
    assert!(
        refusal.contains("POST /files/{name}/tree/{key...}"),
        "{refusal}"
    );
}

#[tokio::test]
async fn an_entry_in_a_project_without_body_file_routes_is_refused_at_start() {
    let project = LongCallProject::create(
        &[LongCallProject::PLAIN],
        &json!([LongCallProject::call("/plain", 60)]),
    );
    let refusal = project.refusal().await;
    assert!(refusal.contains("KY2210"), "{refusal}");
    assert!(refusal.contains("handlers.bodyfile.longcalls"), "{refusal}");
}
