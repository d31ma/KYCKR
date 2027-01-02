#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use futures_util::{SinkExt as _, StreamExt as _};
use kyckr::{
    HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions, ServerKind,
};
use serde_json::Value;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use yckr_contracts::{HandlerRequest, HttpMethod};

#[path = "date_models/old_python.rs"]
mod old_python;
#[path = "date_models/python.rs"]
mod python;

struct DateProject {
    program: &'static str,
    files: &'static [(&'static str, &'static str)],
}

impl DateProject {
    const DEADLINE: Duration = Duration::from_mins(2);

    fn create(&self) -> Option<tempfile::TempDir> {
        if !ProgramProbe::answers(self.program, "--version") {
            eprintln!("skipping: {} is unavailable", self.program);
            return None;
        }
        let root = tempfile::tempdir().expect("project");
        for (relative, source) in self.files {
            let path = root.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("directories");
            std::fs::write(path, source).expect("source");
        }
        Some(root)
    }

    async fn assert_posts(&self, path: &str, cases: &[(&str, &str)]) {
        let Some(root) = self.create() else {
            return;
        };
        let bodies: Vec<&str> = cases.iter().map(|(body, _)| *body).collect();
        let answers = JsonHttp::post_all(root.path(), path, &bodies).await;
        for (answer, (body, expected)) in answers.iter().zip(cases) {
            assert!(answer.contains(expected), "{body}: {answer}");
        }
    }

    async fn assert_gets(&self, cases: &[(&str, &str)]) {
        let Some(root) = self.create() else {
            return;
        };
        let paths: Vec<&str> = cases.iter().map(|(path, _)| *path).collect();
        let answers = JsonHttp::get_all(root.path(), &paths).await;
        for (answer, (path, expected)) in answers.iter().zip(cases) {
            assert!(answer.contains(expected), "{path}: {answer}");
        }
    }

    async fn assert_stream(&self, path: &str, expected: &[&str]) {
        let Some(root) = self.create() else {
            return;
        };
        let answers = JsonHttp::get_all(root.path(), &[path]).await;
        for event in expected {
            assert!(answers[0].contains(event), "{event}: {}", answers[0]);
        }
    }

    async fn assert_message(&self, path: &str, message: &str, expected: &str) {
        let Some(root) = self.create() else {
            return;
        };
        let server = BackendServer::start(root.path(), ServerKind::Development).await;
        let url = format!("ws://127.0.0.1:{}{path}", server.port());
        let request = BackendServer::socket_request(&url).expect("request");
        let (mut socket, _) = tokio_tungstenite::connect_async(request)
            .await
            .expect("socket opens");
        socket
            .send(Message::Text(message.into()))
            .await
            .expect("message sent");
        let answer = tokio::time::timeout(Self::DEADLINE, socket.next())
            .await
            .expect("answer deadline")
            .expect("open socket")
            .expect("readable answer");
        assert_eq!(answer, Message::Text(expected.into()));
        drop(socket);
        server.stop().await;
    }

    async fn assert_job(&self, worker: &str, input: Value, expected: Value) {
        let Some(root) = self.create() else {
            return;
        };
        let source = HandlerSource::discover(root.path(), worker).expect("worker");
        let supervisor =
            HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
        let mut request = HandlerRequest::route("date-job", format!("/{worker}"), HttpMethod::Post);
        request.operation = String::from("worker.run");
        request.arguments = Some(vec![input]);
        let response = supervisor
            .invoke(&source, &request, &HandlerCancellation::default())
            .await
            .expect("invocation");
        assert!(response.error.is_none(), "{:?}", response.error);
        let body = response.body.expect("body").data;
        let answer: Value = serde_json::from_str(&body).expect("JSON answer");
        assert_eq!(answer, expected);
    }
}
