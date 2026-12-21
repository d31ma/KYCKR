#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

struct UploadProject {
    root: tempfile::TempDir,
    folder: tempfile::TempDir,
}

impl UploadProject {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const OPEN_KEY: &'static str = "x-key: open\r\n";
    const MAX_BYTES: u64 = 4096;
    const SMALL_LIMIT_BYTES: usize = 2 * 1024 * 1024;
    const READER: (&'static str, &'static str) =
        ("server/roles/Reader.js", "export default class Reader {}\n");
    const IDENTITY: (&'static str, &'static str) = (
        "server/controllers/AppIdentityProvider.js",
        "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key !== 'open') {\n      return null\n    }\n    return { user: 'reader', roles: ['Reader'] }\n  }\n}\n",
    );
    const UPLOADS: (&'static str, &'static str) = (
        "server/controllers/UploadController.js",
        "@RequestRoute(\"/upload\")\n@Allow(Reader)\nexport class UploadController {\n  static #FILE_SYSTEM = process.getBuiltinModule('node:fs')\n\n  @PostRoute\n  postUpload(@FromBodyFile file) {\n    return { path: file, hex: UploadController.#FILE_SYSTEM.readFileSync(file).toString('hex') }\n  }\n\n  @PostRoute(\"/fail\")\n  postFail(@FromBodyFile file) {\n    throw new Error('handler failed for ' + file)\n  }\n\n  @PostRoute(\"/move\")\n  postMove(@FromBodyFile file, @FromHeader(\"x-target\") target) {\n    UploadController.#FILE_SYSTEM.renameSync(file, target)\n    return { moved: true }\n  }\n}\n",
    );
    const PLAIN: (&'static str, &'static str) = (
        "server/controllers/PlainController.js",
        "@RequestRoute(\"/plain\")\nexport class PlainController {\n  @Public\n  @PostRoute\n  postPlain(@FromBody body) {\n    return { size: body.length }\n  }\n}\n",
    );
    const PUBLIC_UPLOAD: (&'static str, &'static str) = (
        "server/controllers/UploadController.js",
        "@RequestRoute(\"/upload\")\nexport class UploadController {\n  @Public\n  @PostRoute\n  postUpload(@FromBodyFile file) {\n    return { path: file }\n  }\n}\n",
    );

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn create(files: &[(&str, &str)], public: bool) -> Self {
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
            "handlers": { "bodyfile": {
                "folder": project.folder.path(),
                "maxbytes": Self::MAX_BYTES,
                "public": public,
            } }
        });
        std::fs::write(
            project.root.path().join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
        project
    }

    fn standard() -> Self {
        Self::create(
            &[Self::READER, Self::IDENTITY, Self::UPLOADS, Self::PLAIN],
            false,
        )
    }

    fn request(path: &str, extra: &str, body: &[u8]) -> Vec<u8> {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let mut bytes = BackendServer::with_secret(&head).into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }

    async fn exchange(port: u16, request: &[u8]) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        stream.write_all(request).await.expect("request");
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer).await;
        String::from_utf8_lossy(&answer).into_owned()
    }

    async fn answers(&self, requests: &[Vec<u8>]) -> Vec<String> {
        let server = BackendServer::bind(self.root.path(), ServerKind::Development)
            .await
            .expect("bind");
        let port = server.address().port();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let running = tokio::spawn(server.run_until(async {
            let _ = stopped.await;
        }));
        let mut answers = Vec::new();
        for request in requests {
            answers.push(Self::exchange(port, request).await);
        }
        let _ = stop.send(());
        let _ = running.await;
        answers
    }

    fn stored_files(&self) -> Vec<PathBuf> {
        Self::files_under(self.folder.path())
            .into_iter()
            .filter(|path| path.file_name().is_some_and(|name| name != "lock"))
            .collect()
    }

    fn files_under(folder: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .flat_map(|entry| Self::entry_files(&entry.path()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn entry_files(path: &Path) -> Vec<PathBuf> {
        if path.is_dir() {
            return Self::files_under(path);
        }
        vec![path.to_path_buf()]
    }

    fn json_body(answer: &str) -> Value {
        let (_, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        serde_json::from_str(body).expect("JSON body")
    }

    async fn refusal(&self) -> String {
        BackendServer::bind(self.root.path(), ServerKind::Development)
            .await
            .map(|_| ())
            .expect_err("refused")
            .to_string()
    }
}

#[tokio::test]
async fn bytes_that_are_not_utf8_arrive_exactly_and_the_file_is_gone_after() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let body = [0x00_u8, 0xff, 0xfe, 0x80, 0x41, 0x0a];
    let answers = project
        .answers(&[UploadProject::request(
            "/upload",
            UploadProject::OPEN_KEY,
            &body,
        )])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
    let json = UploadProject::json_body(&answers[0]);
    assert_eq!(json["hex"], "00fffe80410a");
    let path = PathBuf::from(json["path"].as_str().expect("path"));
    assert!(
        path.starts_with(project.folder.path()),
        "{}",
        path.display()
    );
    assert!(!path.exists());
    assert!(project.stored_files().is_empty());
}

#[tokio::test]
async fn a_refused_caller_body_is_never_stored() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let answers = project
        .answers(&[UploadProject::request("/upload", "", b"secret bytes")])
        .await;
    assert!(!answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert!(project.stored_files().is_empty());
}

#[tokio::test]
async fn the_file_is_gone_after_a_handler_error() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let answers = project
        .answers(&[UploadProject::request(
            "/upload/fail",
            UploadProject::OPEN_KEY,
            b"data",
        )])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 500"), "{}", answers[0]);
    assert!(project.stored_files().is_empty());
}

#[tokio::test]
async fn a_moved_file_stays_where_the_handler_put_it() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let target_folder = tempfile::tempdir().expect("target");
    let target = target_folder.path().join("kept.bin");
    let header = format!(
        "{}x-target: {}\r\n",
        UploadProject::OPEN_KEY,
        target.display()
    );
    let answers = project
        .answers(&[UploadProject::request(
            "/upload/move",
            &header,
            b"moved bytes",
        )])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(std::fs::read(&target).expect("moved file"), b"moved bytes");
    assert!(project.stored_files().is_empty());
}

#[tokio::test]
async fn a_body_over_maxbytes_is_413_and_leaves_no_file() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let body = vec![b'x'; usize::try_from(UploadProject::MAX_BYTES).expect("size") + 1];
    let answers = project
        .answers(&[UploadProject::request(
            "/upload",
            UploadProject::OPEN_KEY,
            &body,
        )])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 413"), "{}", answers[0]);
    assert!(project.stored_files().is_empty());
}

#[tokio::test]
async fn other_routes_keep_the_default_body_limit() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let body = format!("\"{}\"", "x".repeat(UploadProject::SMALL_LIMIT_BYTES));
    let answers = project
        .answers(&[UploadProject::request("/plain", "", body.as_bytes())])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 413"), "{}", answers[0]);
}

#[tokio::test]
async fn a_public_body_file_route_needs_its_setting() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::create(&[UploadProject::PUBLIC_UPLOAD], false);
    let rendered = project.refusal().await;
    assert!(rendered.contains("KY2210"), "{rendered}");
    assert!(rendered.contains("handlers.bodyfile.public"), "{rendered}");
    let allowed = UploadProject::create(&[UploadProject::PUBLIC_UPLOAD], true);
    let answers = allowed
        .answers(&[UploadProject::request("/upload", "", b"open")])
        .await;
    assert!(answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
}

#[tokio::test]
async fn a_shutdown_during_an_upload_leaves_no_file() {
    if !UploadProject::node_is_available() {
        return;
    }
    let project = UploadProject::standard();
    let server = BackendServer::bind(project.root.path(), ServerKind::Development)
        .await
        .expect("bind");
    let port = server.address().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let running = tokio::spawn(server.run_until(async {
        let _ = stopped.await;
    }));
    let head = format!(
        "POST /upload HTTP/1.1\r\nHost: localhost\r\n{}Content-Length: {}\r\n\r\npart",
        UploadProject::OPEN_KEY,
        UploadProject::MAX_BYTES
    );
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    stream
        .write_all(BackendServer::with_secret(&head).as_bytes())
        .await
        .expect("request");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let _ = stop.send(());
    let _ = running.await;
    drop(stream);
    assert!(project.stored_files().is_empty());
}
