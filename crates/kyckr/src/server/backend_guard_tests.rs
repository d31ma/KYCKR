use super::backend_guard::BackendGuard;
use crate::backend_secret::BackendSecret;
use axum::Router;
use axum::http::HeaderMap;
use axum::routing::get;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct GuardedBackend;

impl GuardedBackend {
    const SECRET: &'static str = "guard-test-secret";

    async fn start() -> SocketAddr {
        let secret = Arc::new(BackendSecret::from_text(String::from(Self::SECRET)));
        let app = Router::new()
            .route(
                "/seen",
                get(|headers: HeaderMap| async move { Self::seen(&headers) }),
            )
            .layer(axum::middleware::from_fn_with_state(
                secret,
                BackendGuard::check,
            ));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move { axum::serve(listener, app).await });
        address
    }

    fn seen(headers: &HeaderMap) -> String {
        let leaked = headers.contains_key(BackendSecret::HEADER);
        format!("handler ran; secret visible to the handler: {leaked}")
    }

    async fn ask(address: SocketAddr, secret_header: &str) -> String {
        let mut stream = TcpStream::connect(address).await.expect("connect");
        let request = format!(
            "GET /seen HTTP/1.1\r\nHost: 127.0.0.1\r\n{secret_header}Connection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Duration::from_secs(30), stream.read_to_end(&mut answer))
            .await
            .expect("answer within 30 s")
            .expect("read");
        String::from_utf8_lossy(&answer).into_owned()
    }
}

#[tokio::test]
async fn a_request_without_the_secret_is_refused_with_403() {
    let backend = GuardedBackend::start().await;
    let answer = GuardedBackend::ask(backend, "").await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(answer.ends_with(BackendGuard::REFUSED), "{answer}");
}

#[tokio::test]
async fn a_request_with_a_wrong_secret_is_refused_with_403() {
    let backend = GuardedBackend::start().await;
    let answer =
        GuardedBackend::ask(backend, "x-tachyon-backend-secret: guard-test-secreT\r\n").await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}

#[tokio::test]
async fn a_request_with_the_secret_reaches_the_handler_without_the_secret_header() {
    let backend = GuardedBackend::start().await;
    let answer =
        GuardedBackend::ask(backend, "x-tachyon-backend-secret: guard-test-secret\r\n").await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(
        answer.ends_with("handler ran; secret visible to the handler: false"),
        "{answer}"
    );
}
