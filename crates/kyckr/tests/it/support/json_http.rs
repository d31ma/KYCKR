#![allow(clippy::expect_used)]

use super::backend_server::BackendServer;
use kyckr::ServerKind;
use std::path::Path;

pub struct JsonHttp;

impl JsonHttp {
    fn post_request(path: &str, body: &str) -> String {
        let length = body.len();
        format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
    }

    fn get_request(path: &str) -> String {
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    }

    pub async fn post_all(root: &Path, path: &str, bodies: &[&str]) -> Vec<String> {
        let requests: Vec<String> = bodies
            .iter()
            .map(|body| Self::post_request(path, body))
            .collect();
        Self::exchange_all(root, &requests).await
    }

    pub async fn get_all(root: &Path, paths: &[&str]) -> Vec<String> {
        let requests: Vec<String> = paths.iter().map(|path| Self::get_request(path)).collect();
        Self::exchange_all(root, &requests).await
    }

    pub async fn exchange_all(root: &Path, requests: &[String]) -> Vec<String> {
        let server = BackendServer::start(root, ServerKind::Development).await;
        let mut responses = Vec::new();
        for request in requests {
            responses.push(server.exchange(request).await);
        }
        server.stop().await;
        responses
    }
}
