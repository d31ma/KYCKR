#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use std::path::Path;
use yckr_serve::internal_headers::InternalHeaders;

struct BackendMode;

impl BackendMode {
    const PAGE: (&'static str, &'static str) = ("client/pages/tac.html", "<test-view1 />");
    const VIEW: (&'static str, &'static str) = (
        "client/components/test/view1/tac.html",
        "<main>Ready</main>",
    );
    const ITEMS: (&'static str, &'static str) = (
        "server/controllers/ItemsController.js",
        "@RequestRoute(\"/items\")\n@Public\nclass ItemsController {\n  @GetRoute\n  getItems() { return [1, 2] }\n}\n",
    );
    const MIDDLEWARE: (&'static str, &'static str) = (
        "middleware.js",
        "export class Middleware {\n  static before(request) {\n    return new Response(null, { status: 204, headers: { 'x-before': `before-${request.method}` } })\n  }\n\n  static after(request) {\n    return new Response(null, { status: 204, headers: { 'x-after': `after-${request.method}` } })\n  }\n}\n",
    );
    const REFUSING_MIDDLEWARE: (&'static str, &'static str) = (
        "middleware.js",
        "export class Middleware {\n  static before(request) {\n    return new Response('signed out', { status: 401, headers: { 'x-refused': 'yes' } })\n  }\n}\n",
    );
    const SAME_NAME_MIDDLEWARE: (&'static str, &'static str) = (
        "middleware.js",
        "export class Middleware {\n  static after(request) {\n    return new Response(null, { status: 204, headers: { 'cache-control': 'private', 'x-after': 'yes' } })\n  }\n}\n",
    );
    const FAILING_MIDDLEWARE: (&'static str, &'static str) = (
        "middleware.js",
        "export class Middleware {\n  static after(request) {\n    process.exit(3)\n  }\n}\n",
    );
    const CHAT_MODEL: (&'static str, &'static str) = (
        "server/models/ChatMessage.py",
        "from dataclasses import dataclass\n\n\n@dataclass\nclass ChatMessage:\n    text: str\n",
    );
    const CHAT: (&'static str, &'static str) = (
        "server/controllers/ChatController.py",
        "from models import ChatMessage\n\n\n@socket_route(\"/chat\")\n@public\nclass ChatController:\n    @on_open\n    def on_open(self, session):\n        session.send(ChatMessage(\"welcome\"))\n\n    @on_message\n    def on_message(self, session, message: ChatMessage):\n        session.send(ChatMessage(f\"echo {message.text}\"))\n",
    );
    const TOPIC: (&'static str, &'static str) = (
        "server/models/OrderPlaced.py",
        "from dataclasses import dataclass\n\n\n@topic\n@public\n@dataclass\nclass OrderPlaced:\n    id: str\n",
    );
    const NODE: &'static str = "node";
    const PYTHON: &'static str = "python3";
    const VERSION_FLAG: &'static str = "--version";
    const ITEMS_CALL: &'static str = "GET /items";
    const PAGE_CALL: &'static str = "GET /";
    const API: &'static str = "Accept: application/json\r\nSec-Fetch-Mode: cors\r\n";
    const ITEMS_BODY: &'static str = "[1,2]";
    const X_AFTER: &'static str = "x-after";
    const AFTER_GET: &'static str = "x-after: after-GET";
    const BEFORE: &'static str = "middleware-before";
    const AFTER: &'static str = "middleware-after";
    const CONTINUE: &'static str = "continue";
    const RESPOND: &'static str = "respond";
    const ADD_HEADERS: &'static str = "add-headers";
    const UNKNOWN_CALL: &'static str = "run-anything";
    const OK: &'static str = "HTTP/1.1 200";
    const HTML: &'static str = "text/html";
    const NO_STORE: &'static str = "no-store";

    fn is_ready(program: &str) -> bool {
        let ready = Toolchain::checked(program, ProgramProbe::answers(program, Self::VERSION_FLAG));
        if !ready {
            eprintln!("skipping: {program} is unavailable");
        }
        ready
    }

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, text) in files {
            let path = root.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
            std::fs::write(path, text).expect("file");
        }
        root
    }

    fn request(method_and_path: &str, headers: &str) -> String {
        format!(
            "{method_and_path} HTTP/1.1\r\nHost: localhost\r\n{headers}Connection: close\r\n\r\n"
        )
    }

    fn call(value: &str) -> String {
        format!("{}: {value}\r\n", InternalHeaders::BACKEND_CALL)
    }

    fn after_call() -> String {
        format!(
            "{}{}: 200\r\n{}content-type: {}\r\n",
            Self::call(Self::AFTER),
            InternalHeaders::STATUS,
            InternalHeaders::RESPONSE_PREFIX,
            Self::HTML,
        )
    }

    fn after_page_call() -> String {
        format!(
            "{}{}cache-control: {}\r\n",
            Self::after_call(),
            InternalHeaders::RESPONSE_PREFIX,
            Self::NO_STORE,
        )
    }

    fn call_line(value: &str) -> String {
        format!("{}: {value}", InternalHeaders::BACKEND_CALL)
    }

    fn header_list_line(value: &str) -> String {
        format!("{}: {value}", InternalHeaders::HEADER_LIST)
    }

    async fn answer(root: &Path, request: &str) -> String {
        let backend = BackendServer::start(root, ServerKind::Development).await;
        let answer = backend.exchange(request).await;
        backend.stop().await;
        answer
    }

    async fn page_call(root: &Path, headers: &str) -> String {
        Self::answer(root, &Self::request(Self::PAGE_CALL, headers)).await
    }

    fn header_line<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
        let prefix = format!("{name}:");
        answer
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with(&prefix))
    }

    fn body(answer: &str) -> &str {
        answer.split("\r\n\r\n").nth(1).unwrap_or_default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_api_answer_from_the_backend_matches_the_site_server() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::ITEMS,
        BackendMode::MIDDLEWARE,
    ]);
    let request = BackendMode::request(BackendMode::ITEMS_CALL, BackendMode::API);
    let answer = BackendMode::answer(root.path(), &request).await;
    assert!(answer.starts_with(BackendMode::OK), "{answer}");
    assert_eq!(
        BackendMode::body(&answer),
        BackendMode::ITEMS_BODY,
        "{answer}"
    );
    assert_eq!(
        BackendMode::header_line(&answer, BackendMode::X_AFTER),
        Some(BackendMode::AFTER_GET)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backend_serves_no_pages() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[BackendMode::PAGE, BackendMode::VIEW, BackendMode::ITEMS]);
    let answer = BackendMode::page_call(
        root.path(),
        "Accept: text/html\r\nSec-Fetch-Mode: navigate\r\n",
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_middleware_before_call_says_continue_when_the_middleware_lets_the_page_through() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::MIDDLEWARE,
    ]);
    let answer = BackendMode::page_call(root.path(), &BackendMode::call(BackendMode::BEFORE)).await;
    assert!(answer.starts_with(BackendMode::OK), "{answer}");
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::BACKEND_CALL),
        Some(BackendMode::call_line(BackendMode::CONTINUE).as_str())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_middleware_before_call_returns_the_middleware_answer_when_it_refuses() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::REFUSING_MIDDLEWARE,
    ]);
    let answer = BackendMode::page_call(root.path(), &BackendMode::call(BackendMode::BEFORE)).await;
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    assert_eq!(
        BackendMode::header_line(&answer, "x-refused"),
        Some("x-refused: yes")
    );
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::BACKEND_CALL),
        Some(BackendMode::call_line(BackendMode::RESPOND).as_str())
    );
    assert_eq!(BackendMode::body(&answer), "signed out");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_middleware_after_call_lists_the_headers_that_the_site_server_adds_to_a_page() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::MIDDLEWARE,
    ]);
    let answer = BackendMode::page_call(root.path(), &BackendMode::after_call()).await;
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::BACKEND_CALL),
        Some(BackendMode::call_line(BackendMode::ADD_HEADERS).as_str())
    );
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::HEADER_LIST),
        Some(BackendMode::header_list_line(r#"[["x-after","after-GET"]]"#).as_str())
    );
    assert_eq!(BackendMode::body(&answer), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_topic_stream_and_a_socket_open_through_the_backend() {
    if !BackendMode::is_ready(BackendMode::PYTHON) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::CHAT_MODEL,
        BackendMode::CHAT,
        BackendMode::TOPIC,
    ]);
    let backend = BackendServer::start(root.path(), ServerKind::Development).await;
    let topic = backend
        .head(&BackendMode::request(
            "GET /.tachyon/topics/order-placed",
            "Accept: text/event-stream\r\n",
        ))
        .await;
    let socket = backend
        .head(
            "GET /chat HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
        )
        .await;
    backend.stop().await;
    assert!(topic.starts_with(BackendMode::OK), "{topic}");
    assert!(socket.starts_with("HTTP/1.1 101"), "{socket}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_middleware_header_with_the_name_of_a_real_header_replaces_it_as_before() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::SAME_NAME_MIDDLEWARE,
    ]);
    let answer = BackendMode::page_call(root.path(), &BackendMode::after_page_call()).await;
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::HEADER_LIST),
        Some(
            BackendMode::header_list_line(r#"[["cache-control","private"],["x-after","yes"]]"#)
                .as_str()
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_after_middleware_keeps_the_page_answer() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::FAILING_MIDDLEWARE,
    ]);
    let answer = BackendMode::page_call(root.path(), &BackendMode::after_page_call()).await;
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::BACKEND_CALL),
        Some(BackendMode::call_line(BackendMode::ADD_HEADERS).as_str())
    );
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::HEADER_LIST),
        Some(BackendMode::header_list_line("[]").as_str())
    );
    assert_eq!(BackendMode::body(&answer), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_backend_call_value_with_the_secret_is_an_ordinary_request() {
    if !BackendMode::is_ready(BackendMode::NODE) {
        return;
    }
    let root = BackendMode::project(&[
        BackendMode::PAGE,
        BackendMode::VIEW,
        BackendMode::ITEMS,
        BackendMode::MIDDLEWARE,
    ]);
    let headers = format!(
        "Accept: application/json\r\n{}",
        BackendMode::call(BackendMode::UNKNOWN_CALL)
    );
    let request = BackendMode::request(BackendMode::ITEMS_CALL, &headers);
    let answer = BackendMode::answer(root.path(), &request).await;
    assert!(answer.starts_with(BackendMode::OK), "{answer}");
    assert_eq!(BackendMode::body(&answer), BackendMode::ITEMS_BODY);
    assert_eq!(
        BackendMode::header_line(&answer, BackendMode::X_AFTER),
        Some(BackendMode::AFTER_GET)
    );
    assert_eq!(
        BackendMode::header_line(&answer, InternalHeaders::BACKEND_CALL),
        None
    );
}
