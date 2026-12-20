#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::ServerKind;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const BODY_BYTES: usize = 20 * 1024 * 1024;
const CHUNK_BYTES: usize = 64 * 1024;
const ATTEMPTS: usize = 20;
const DEADLINE: Duration = Duration::from_secs(30);

fn write_project(root: &Path) {
    let path = root.join("server/controllers/UploadController.js");
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(
        path,
        r"
@RequestRoute('/upload')
@Public
export class UploadController {
  @PostRoute
  async post(request) {
    return { size: (await request.text()).length }
  }
}
",
    )
    .expect("source");
}

async fn start(project: &Path) -> (u16, tokio::sync::oneshot::Sender<()>) {
    write_project(project);
    let server = BackendServer::bind(project, ServerKind::Development)
        .await
        .expect("bind");
    let port = server.address().port();
    let (stop, wait) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(async move {
        server
            .run_until(async {
                let _stopped = wait.await;
            })
            .await
    });
    (port, stop)
}

fn upload_head(length: usize, connection: &str) -> String {
    BackendServer::with_secret(&format!(
        "POST /upload HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\n\
         Content-Length: {length}\r\nConnection: {connection}\r\n\r\n"
    ))
}

async fn send_body(stream: &mut tokio::net::tcp::OwnedWriteHalf) -> std::io::Result<()> {
    let chunk = vec![b'a'; CHUNK_BYTES];
    for _ in 0..BODY_BYTES / CHUNK_BYTES {
        stream.write_all(&chunk).await?;
    }
    stream.flush().await
}

async fn read_head(stream: &mut tokio::net::tcp::OwnedReadHalf) -> std::io::Result<String> {
    let mut answer = Vec::new();
    let mut byte = [0_u8; 1];
    while !answer.ends_with(b"\r\n\r\n") {
        let read = stream.read(&mut byte).await?;
        if read == 0 {
            break;
        }
        answer.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

async fn status_while_sending(port: u16) -> String {
    let stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    let (mut reader, mut writer) = stream.into_split();
    writer
        .write_all(upload_head(BODY_BYTES, "close").as_bytes())
        .await
        .expect("head");
    let sending = tokio::spawn(async move { send_body(&mut writer).await });
    let head = tokio::time::timeout(DEADLINE, read_head(&mut reader))
        .await
        .expect("answer within the deadline");
    sending.abort();
    head.unwrap_or_else(|error| format!("read failed: {error:?}"))
}

async fn send_all_then_read(port: u16) -> std::io::Result<String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let (mut reader, mut writer) = stream.into_split();
    writer
        .write_all(upload_head(BODY_BYTES, "close").as_bytes())
        .await?;
    send_body(&mut writer).await?;
    read_head(&mut reader).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_over_the_limit_gets_its_413_while_the_client_still_sends() {
    let project = tempfile::tempdir().expect("project");
    let (port, stop) = start(project.path()).await;
    let mut heads = Vec::new();
    for _ in 0..ATTEMPTS {
        heads.push(status_while_sending(port).await);
    }
    let _stopped = stop.send(());
    let refused = heads
        .iter()
        .filter(|head| head.starts_with("HTTP/1.1 413"))
        .count();
    assert_eq!(refused, ATTEMPTS, "{heads:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_keeps_sending_after_the_answer_is_not_reset() {
    let project = tempfile::tempdir().expect("project");
    let (port, stop) = start(project.path()).await;
    let mut results = Vec::new();
    for _ in 0..ATTEMPTS {
        results.push(
            tokio::time::timeout(DEADLINE, send_all_then_read(port))
                .await
                .expect("finished within the deadline"),
        );
    }
    let _stopped = stop.send(());
    let refused = results
        .iter()
        .filter(|result| matches!(result, Ok(head) if head.starts_with("HTTP/1.1 413")))
        .count();
    assert_eq!(refused, ATTEMPTS, "{results:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn normal_uploads_share_one_kept_alive_connection() {
    let project = tempfile::tempdir().expect("project");
    let (port, stop) = start(project.path()).await;
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    let mut answers = Vec::new();
    for _ in 0..2 {
        let request = format!("{}hello", upload_head(5, "keep-alive"));
        stream.write_all(request.as_bytes()).await.expect("write");
        answers.push(read_answer(&mut stream).await);
    }
    let _stopped = stop.send(());
    assert!(answers[0].starts_with("HTTP/1.1 200"), "{answers:#?}");
    assert!(answers[1].starts_with("HTTP/1.1 200"), "{answers:#?}");
    assert!(answers[1].contains(r#""size":5"#), "{answers:#?}");
}

async fn read_answer(stream: &mut TcpStream) -> String {
    let mut answer = Vec::new();
    let mut buffer = [0_u8; 4096];
    while !String::from_utf8_lossy(&answer).contains('}') {
        let read = tokio::time::timeout(DEADLINE, stream.read(&mut buffer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        assert!(read > 0, "closed early");
        answer.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8_lossy(&answer).into_owned()
}
