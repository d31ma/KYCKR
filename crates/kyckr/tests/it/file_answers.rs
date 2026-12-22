#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use std::path::Path;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;

struct FileProject;

impl FileProject {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const CONTENT: &'static str = "0123456789abcdefghij";
    const OPEN_KEY: &'static str = "x-key: open\r\n";
    const SLOW_DOWNLOADS: usize = 20;
    const BIG_FILE_BYTES: usize = 8 * 1024 * 1024;
    const FILES: [(&'static str, &'static str); 4] = [
        ("server/roles/Reader.js", "export default class Reader {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key !== 'open') {\n      return null\n    }\n    return { user: 'reader', roles: ['Reader'] }\n  }\n}\n",
        ),
        (
            "server/controllers/MediaController.js",
            "@RequestRoute(\"/media\")\n@Allow(Reader)\nexport class MediaController {\n  /** @returns {string} */\n  @GetRoute(\"/{name}\")\n  @FileAnswer(\"media\")\n  getFile(@FromPath name) {\n    return this.#pick(name)\n  }\n\n  #pick(name) {\n    if (name === 'none') {\n      return ''\n    }\n    return name\n  }\n\n  /** @returns {Response} */\n  @GetRoute(\"/own/{name}\")\n  @FileAnswer(\"media\")\n  getOwn(@FromPath name) {\n    return new Response(name, { status: 200, headers: { 'x-own': 'kept', 'cache-control': 'max-age=60' } })\n  }\n\n  /** @returns {Response} */\n  @GetRoute(\"/typed/{kind}/{name}\")\n  @FileAnswer(\"media\")\n  getTyped(@FromPath kind, @FromPath name) {\n    return new Response(name, { status: 200, headers: { 'content-type': kind.replace('-', '/') } })\n  }\n}\n",
        ),
        (
            "server/controllers/PlainController.js",
            "@RequestRoute(\"/plain\")\nexport class PlainController {\n  @Public\n  @GetRoute\n  getPlain() {\n    return { plain: true }\n  }\n}\n",
        ),
    ];

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn write(root: &Path, media: &Path, folder_name: &str) {
        for (relative, source) in Self::FILES {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
        let application = serde_json::json!({
            "handlers": { "files": { folder_name: { "folder": media } } }
        });
        std::fs::write(
            root.join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
    }

    fn media() -> tempfile::TempDir {
        let media = tempfile::tempdir().expect("media");
        std::fs::write(media.path().join("a.txt"), Self::CONTENT).expect("file");
        std::fs::write(media.path().join("a.pdf"), Self::CONTENT).expect("file");
        std::fs::write(media.path().join("page.html"), Self::CONTENT).expect("file");
        std::fs::write(
            media.path().join("big.bin"),
            vec![b'x'; Self::BIG_FILE_BYTES],
        )
        .expect("big file");
        media
    }

    fn request(method: &str, path: &str, extra: &str) -> String {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    fn get(path: &str, extra: &str) -> String {
        Self::request("GET", path, &format!("{}{extra}", Self::OPEN_KEY))
    }

    async fn answers(requests: &[String]) -> Vec<String> {
        let root = tempfile::tempdir().expect("project");
        let media = Self::media();
        Self::write(root.path(), media.path(), "media");
        JsonHttp::exchange_all(root.path(), requests).await
    }

    fn header_values<'answer>(head: &'answer str, name: &str) -> Vec<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
            .collect()
    }

    fn split(answer: &str) -> (&str, &str) {
        answer.split_once("\r\n\r\n").expect("HTTP answer")
    }
}

#[tokio::test]
async fn a_file_answer_sends_the_whole_file_with_200() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[FileProject::get("/media/a.txt", "")]).await;
    let (head, body) = FileProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(body, FileProject::CONTENT);
    assert_eq!(FileProject::header_values(head, "content-length"), ["20"]);
    assert_eq!(
        FileProject::header_values(head, "x-content-type-options"),
        ["nosniff"]
    );
}

#[tokio::test]
async fn a_file_answer_with_one_range_gives_206() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers =
        FileProject::answers(&[FileProject::get("/media/a.txt", "Range: bytes=2-5\r\n")]).await;
    let (head, body) = FileProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 206"), "{}", answers[0]);
    assert_eq!(body, "2345");
    assert_eq!(
        FileProject::header_values(head, "content-range"),
        ["bytes 2-5/20"]
    );
}

#[tokio::test]
async fn a_range_outside_the_file_gives_416() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers =
        FileProject::answers(&[FileProject::get("/media/a.txt", "Range: bytes=50-60\r\n")]).await;
    assert!(answers[0].starts_with("HTTP/1.1 416"), "{}", answers[0]);
}

#[tokio::test]
async fn a_matching_etag_gives_304() {
    if !FileProject::node_is_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let media = FileProject::media();
    FileProject::write(root.path(), media.path(), "media");
    let first = JsonHttp::exchange_all(root.path(), &[FileProject::get("/media/a.txt", "")]).await;
    let (head, _) = FileProject::split(&first[0]);
    let etag = FileProject::header_values(head, "etag")[0].to_owned();
    let condition = format!("If-None-Match: {etag}\r\n");
    let answers =
        JsonHttp::exchange_all(root.path(), &[FileProject::get("/media/a.txt", &condition)]).await;
    assert!(answers[0].starts_with("HTTP/1.1 304"), "{}", answers[0]);
}

#[tokio::test]
async fn a_missing_file_an_empty_answer_and_a_way_out_give_404() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[
        FileProject::get("/media/missing.txt", ""),
        FileProject::get("/media/none", ""),
        FileProject::get("/media/..%2F..%2Fetc%2Fpasswd", ""),
        FileProject::get("/media/%2Fetc%2Fpasswd", ""),
        FileProject::get("/media/..%5C..%5Cwindows", ""),
    ])
    .await;
    for answer in &answers {
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        assert!(!answer.contains("root:"), "{answer}");
    }
}

#[tokio::test]
async fn head_gives_the_file_headers_without_a_body() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[FileProject::request(
        "HEAD",
        "/media/a.txt",
        FileProject::OPEN_KEY,
    )])
    .await;
    let (head, body) = FileProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(FileProject::header_values(head, "content-length"), ["20"]);
    assert_eq!(body, "");
}

#[tokio::test]
async fn the_handler_own_headers_stay() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[FileProject::get("/media/own/a.txt", "")]).await;
    let (head, body) = FileProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(body, FileProject::CONTENT);
    assert_eq!(FileProject::header_values(head, "x-own"), ["kept"]);
    assert_eq!(
        FileProject::header_values(head, "cache-control"),
        ["max-age=60"]
    );
}

#[tokio::test]
async fn the_access_check_comes_before_the_file() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[FileProject::request("GET", "/media/a.txt", "")]).await;
    assert!(!answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert!(!answers[0].contains(FileProject::CONTENT), "{}", answers[0]);
}

#[tokio::test]
async fn an_unknown_folder_name_stops_the_start() {
    if !FileProject::node_is_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let media = FileProject::media();
    FileProject::write(root.path(), media.path(), "other");
    let rendered = BackendServer::bind(root.path(), ServerKind::Development)
        .await
        .map(|_| ())
        .expect_err("refused")
        .to_string();
    assert!(rendered.contains("KY2211"), "{rendered}");
    assert!(rendered.contains("media"), "{rendered}");
}

#[tokio::test]
async fn slow_downloads_leave_the_handler_places_free() {
    if !FileProject::node_is_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let media = FileProject::media();
    FileProject::write(root.path(), media.path(), "media");
    let server = BackendServer::bind(root.path(), ServerKind::Development)
        .await
        .expect("bind");
    let port = server.address().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let running = tokio::spawn(server.run_until(async {
        let _ = stopped.await;
    }));
    let mut slow = Vec::new();
    for _ in 0..FileProject::SLOW_DOWNLOADS {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let request = BackendServer::with_secret(&FileProject::get("/media/big.bin", ""));
        stream.write_all(request.as_bytes()).await.expect("request");
        slow.push(stream);
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let plain = BackendServer::with_secret(&FileProject::request("GET", "/plain", ""));
    let answer = BackendServer::exchange_on(port, &plain).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    drop(slow);
    let _ = stop.send(());
    let _ = running.await;
}

#[tokio::test]
async fn a_pdf_file_answer_names_its_type_in_every_kind_of_answer() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[
        FileProject::get("/media/a.pdf", ""),
        FileProject::get("/media/a.pdf", "Range: bytes=2-5\r\n"),
        FileProject::request("HEAD", "/media/a.pdf", FileProject::OPEN_KEY),
    ])
    .await;
    for (answer, status) in answers.iter().zip(["200", "206", "200"]) {
        let (head, _) = FileProject::split(answer);
        assert!(head.starts_with(&format!("HTTP/1.1 {status}")), "{answer}");
        assert_eq!(
            FileProject::header_values(head, "content-type"),
            ["application/pdf"],
            "{answer}"
        );
        assert_eq!(
            FileProject::header_values(head, "x-content-type-options"),
            ["nosniff"]
        );
        assert_eq!(
            FileProject::header_values(head, "etag").len(),
            1,
            "{answer}"
        );
        assert_eq!(
            FileProject::header_values(head, "last-modified").len(),
            1,
            "{answer}"
        );
    }
}

#[tokio::test]
async fn a_page_file_is_never_sent_as_a_page() {
    if !FileProject::node_is_available() {
        return;
    }
    let answers = FileProject::answers(&[
        FileProject::get("/media/page.html", ""),
        FileProject::get("/media/typed/text-html/a.txt", ""),
        FileProject::get("/media/typed/image-png/a.txt", ""),
    ])
    .await;
    let types: Vec<Vec<&str>> = answers
        .iter()
        .map(|answer| FileProject::header_values(FileProject::split(answer).0, "content-type"))
        .collect();
    assert_eq!(types[0], ["application/octet-stream"], "{}", answers[0]);
    assert_eq!(types[1], ["text/plain; charset=utf-8"], "{}", answers[1]);
    assert_eq!(types[2], ["image/png"], "{}", answers[2]);
    let disposition =
        FileProject::header_values(FileProject::split(&answers[0]).0, "content-disposition");
    assert!(disposition[0].starts_with("attachment;"), "{}", answers[0]);
}
