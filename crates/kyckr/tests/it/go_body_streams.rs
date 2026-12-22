#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct GoBodyStreams;

impl GoBodyStreams {
    const BIG_BYTES: usize = 24 * 1024 * 1024;
    const PIECE_BYTES: usize = 64 * 1024;
    const HUGE_BYTES: usize = 200 * 1024 * 1024;
    const STALL: Duration = Duration::from_secs(3);
    const GROWTH_LIMIT_KIB: u64 = 96 * 1024;
    const FILES: [(&str, &str); 1] = [(
        "server/controllers/ArchiveController.go",
        "import (\n\t\"errors\"\n\t\"io\"\n\t\"net/http\"\n\t\"strconv\"\n)\n\n// @RequestRoute(\"/archive\")\n// @Public\ntype ArchiveController struct{}\n\n// @GetRoute(\"/{pieces}\")\nfunc (controller *ArchiveController) GetArchive(\n\t// @FromPath\n\tpieces string,\n) *http.Response {\n\tcount, _ := strconv.Atoi(pieces)\n\treader, writer := io.Pipe()\n\tgo controller.fill(writer, count)\n\theader := http.Header{}\n\theader.Set(\"content-type\", \"application/zip\")\n\theader.Set(\"content-disposition\", \"attachment; filename=\\\"folder.zip\\\"\")\n\treturn &http.Response{StatusCode: http.StatusOK, Header: header, Body: reader, ContentLength: -1}\n}\n\n// @GetRoute(\"/broken/{pieces}\")\nfunc (controller *ArchiveController) GetBroken(\n\t// @FromPath\n\tpieces string,\n) *http.Response {\n\tcount, _ := strconv.Atoi(pieces)\n\treader, writer := io.Pipe()\n\tgo controller.fail(writer, count)\n\treturn &http.Response{StatusCode: http.StatusOK, Header: http.Header{}, Body: reader, ContentLength: -1}\n}\n\nfunc (controller *ArchiveController) piece(number int) []byte {\n\tpiece := make([]byte, 65536)\n\tfor index := range piece {\n\t\tpiece[index] = byte((number + index) % 251)\n\t}\n\treturn piece\n}\n\nfunc (controller *ArchiveController) fill(writer *io.PipeWriter, count int) {\n\tcontroller.writeAll(writer, count)\n\twriter.Close()\n}\n\nfunc (controller *ArchiveController) writeAll(writer *io.PipeWriter, count int) {\n\tfor number := 0; number < count; number++ {\n\t\twriter.Write(controller.piece(number))\n\t}\n}\n\nfunc (controller *ArchiveController) fail(writer *io.PipeWriter, count int) {\n\tcontroller.writeAll(writer, count)\n\twriter.CloseWithError(errors.New(\"disk went away\"))\n}\n",
    )];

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

    fn expected(pieces: usize) -> Vec<u8> {
        let mut body = Vec::with_capacity(pieces * Self::PIECE_BYTES);
        for number in 0..pieces {
            for index in 0..Self::PIECE_BYTES {
                body.push(u8::try_from((number + index) % 251).expect("byte"));
            }
        }
        body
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

    async fn exchange(port: u16, method: &str, path: &str) -> Vec<u8> {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let request =
            format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream
            .write_all(BackendServer::with_secret(&request).as_bytes())
            .await
            .expect("request");
        let mut response = Vec::new();
        let _read = tokio::time::timeout(Duration::from_mins(2), stream.read_to_end(&mut response))
            .await
            .expect("answer within the deadline");
        response
    }

    async fn open(port: u16, path: &str) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream
            .write_all(BackendServer::with_secret(&request).as_bytes())
            .await
            .expect("request");
        stream
    }

    async fn read_some(stream: &mut TcpStream) -> usize {
        let mut chunk = vec![0_u8; 64 * 1024];
        stream.read(&mut chunk).await.expect("read")
    }

    async fn read_rest(stream: &mut TcpStream) -> usize {
        let mut chunk = vec![0_u8; 1024 * 1024];
        let mut total = 0;
        loop {
            let count = stream.read(&mut chunk).await.expect("read");
            if count == 0 {
                return total;
            }
            total += count;
        }
    }

    fn resident_kib() -> u64 {
        let output = Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .expect("ps");
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("resident size")
    }

    fn split(response: &[u8]) -> (String, Vec<u8>) {
        let end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("HTTP head");
        let head = String::from_utf8_lossy(&response[..end]).to_lowercase();
        (head, response[end + 4..].to_vec())
    }

    fn dechunk(body: &[u8]) -> Option<Vec<u8>> {
        let mut output = Vec::new();
        let mut rest = body;
        loop {
            let line_end = rest.windows(2).position(|window| window == b"\r\n")?;
            let size_text = String::from_utf8_lossy(&rest[..line_end]).into_owned();
            let size = usize::from_str_radix(size_text.trim(), 16).ok()?;
            rest = &rest[line_end + 2..];
            if size == 0 {
                return Some(output);
            }
            output.extend_from_slice(rest.get(..size)?);
            rest = rest.get(size + 2..)?;
        }
    }
}

#[tokio::test]
async fn a_go_body_far_above_the_frame_limit_arrives_byte_exact() {
    if !GoBodyStreams::go_available() {
        return;
    }
    let root = GoBodyStreams::project();
    let (port, _stop) = GoBodyStreams::serve(root.path()).await;
    let pieces = GoBodyStreams::BIG_BYTES / GoBodyStreams::PIECE_BYTES;
    let response = GoBodyStreams::exchange(port, "GET", &format!("/archive/{pieces}")).await;
    let (head, body) = GoBodyStreams::split(&response);
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert!(head.contains("content-type: application/zip"), "{head}");
    assert!(
        head.contains("attachment; filename=\"folder.zip\""),
        "{head}"
    );
    let body = GoBodyStreams::dechunk(&body).expect("complete chunked body");
    assert_eq!(body.len(), GoBodyStreams::BIG_BYTES);
    assert!(body == GoBodyStreams::expected(pieces), "body differs");
}

#[tokio::test]
async fn a_go_body_that_fails_midway_is_not_a_complete_answer() {
    if !GoBodyStreams::go_available() {
        return;
    }
    let root = GoBodyStreams::project();
    let (port, _stop) = GoBodyStreams::serve(root.path()).await;
    let response = GoBodyStreams::exchange(port, "GET", "/archive/broken/40").await;
    let (head, body) = GoBodyStreams::split(&response);
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert!(
        head.contains("content-type: application/octet-stream"),
        "{head}"
    );
    assert_eq!(GoBodyStreams::dechunk(&body), None);
}

#[tokio::test]
async fn head_on_a_go_body_route_sends_the_headers_only() {
    if !GoBodyStreams::go_available() {
        return;
    }
    let root = GoBodyStreams::project();
    let (port, _stop) = GoBodyStreams::serve(root.path()).await;
    let response = GoBodyStreams::exchange(port, "HEAD", "/archive/4").await;
    let (head, body) = GoBodyStreams::split(&response);
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert!(head.contains("content-type: application/zip"), "{head}");
    assert!(body.is_empty());
}

#[tokio::test]
async fn a_stalled_client_does_not_make_server_memory_grow() {
    if !GoBodyStreams::go_available() {
        return;
    }
    let root = GoBodyStreams::project();
    let (port, _stop) = GoBodyStreams::serve(root.path()).await;
    let pieces = GoBodyStreams::HUGE_BYTES / GoBodyStreams::PIECE_BYTES;
    let mut stream = GoBodyStreams::open(port, &format!("/archive/{pieces}")).await;
    let first = GoBodyStreams::read_some(&mut stream).await;
    assert!(first > 0);
    let before = GoBodyStreams::resident_kib();
    tokio::time::sleep(GoBodyStreams::STALL).await;
    let after = GoBodyStreams::resident_kib();
    assert!(
        after.saturating_sub(before) < GoBodyStreams::GROWTH_LIMIT_KIB,
        "grew from {before} KiB to {after} KiB"
    );
    let rest = tokio::time::timeout(
        Duration::from_mins(3),
        GoBodyStreams::read_rest(&mut stream),
    )
    .await
    .expect("body within the deadline");
    assert!(first + rest > GoBodyStreams::HUGE_BYTES);
}

#[tokio::test]
async fn a_client_that_leaves_midway_leaves_the_route_working() {
    if !GoBodyStreams::go_available() {
        return;
    }
    let root = GoBodyStreams::project();
    let (port, _stop) = GoBodyStreams::serve(root.path()).await;
    let mut stream = GoBodyStreams::open(port, "/archive/2000").await;
    assert!(GoBodyStreams::read_some(&mut stream).await > 0);
    drop(stream);
    let response = GoBodyStreams::exchange(port, "GET", "/archive/2").await;
    let (head, body) = GoBodyStreams::split(&response);
    assert!(head.starts_with("http/1.1 200"), "{head}");
    let body = GoBodyStreams::dechunk(&body).expect("complete chunked body");
    assert!(body == GoBodyStreams::expected(2), "body differs");
}
