#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::net::{Ipv4Addr, TcpListener};

struct ListenerProject {
    root: tempfile::TempDir,
}

impl ListenerProject {
    const PAGE_PATH: &'static str = "server/controllers/PageController.js";
    const PAGE: &'static str = "@RequestRoute(\"/page\")\n@Public\nclass PageController {\n  @GetRoute\n  getPage() { return { side: \"page\" }; }\n}\n";
    const OBJECT_PATH: &'static str = "server/controllers/ObjectController.js";
    const OBJECT: &'static str = "@RequestRoute(\"/demo\")\n@Public\nclass ObjectController {\n  @GetRoute\n  getBucket() { return { side: \"objects\" }; }\n}\n";
    const APPLICATION_PATH: &'static str = "server/application.json";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const OK: &'static str = "HTTP/1.1 200";
    const NOT_FOUND: &'static str = "HTTP/1.1 404";
    const PAGE_REQUEST: &'static str = "GET /page HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const OBJECT_REQUEST: &'static str = "GET /demo HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const LISTED_HOST_REQUEST: &'static str = "GET /demo HTTP/1.1\r\nHost: objects.example.test\r\nConnection: close\r\n\r\n";
    const UNLISTED_HOST_REQUEST: &'static str = "GET /demo HTTP/1.1\r\nHost: other.example.test\r\nConnection: close\r\n\r\n";
    const FORBIDDEN: &'static str = "HTTP/1.1 403";

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listener");
        listener.local_addr().expect("address").port()
    }

    fn create(application: &str) -> Self {
        let root = tempfile::tempdir().expect("project");
        Self::write(root.path(), Self::PAGE_PATH, Self::PAGE);
        Self::write(root.path(), Self::OBJECT_PATH, Self::OBJECT);
        Self::write(root.path(), Self::APPLICATION_PATH, application);
        Self { root }
    }

    fn write(root: &std::path::Path, relative: &str, text: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    fn group_application(port: u16) -> String {
        format!(
            r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"],"hosts":["objects.example.test"]}}}}}}"#
        )
    }

    fn twin_application(port: u16) -> String {
        format!(
            r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"]}},"mirror":{{"port":{port},"controllers":["PageController"]}}}}}}"#
        )
    }

    async fn on_group(port: u16, request: &str) -> String {
        BackendServer::exchange_on(port, request).await
    }
}

#[tokio::test]
async fn a_group_route_is_answered_on_its_own_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, ListenerProject::OBJECT_REQUEST).await;
    server.stop().await;
    assert!(answer.starts_with(ListenerProject::OK), "{answer}");
}

#[tokio::test]
async fn a_group_route_is_not_found_on_the_main_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = server.exchange(ListenerProject::OBJECT_REQUEST).await;
    server.stop().await;
    assert!(answer.starts_with(ListenerProject::NOT_FOUND), "{answer}");
}

#[tokio::test]
async fn a_main_route_is_not_found_on_a_group_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let page = server.exchange(ListenerProject::PAGE_REQUEST).await;
    let answer = ListenerProject::on_group(port, ListenerProject::PAGE_REQUEST).await;
    server.stop().await;
    assert!(page.starts_with(ListenerProject::OK), "{page}");
    assert!(answer.starts_with(ListenerProject::NOT_FOUND), "{answer}");
}

#[tokio::test]
async fn a_group_listener_answers_its_own_host_list() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let listed = ListenerProject::on_group(port, ListenerProject::LISTED_HOST_REQUEST).await;
    let unlisted = ListenerProject::on_group(port, ListenerProject::UNLISTED_HOST_REQUEST).await;
    server.stop().await;
    assert!(listed.starts_with(ListenerProject::OK), "{listed}");
    assert!(unlisted.starts_with(ListenerProject::FORBIDDEN), "{unlisted}");
}

#[tokio::test]
async fn two_listeners_on_one_port_stop_the_start() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::twin_application(port));
    let failure = BackendServer::bind(project.root.path(), kyckr::ServerKind::Development)
        .await
        .expect_err("refused");
    let rendered = failure.to_string();
    assert!(rendered.contains("listeners.mirror.port"), "{rendered}");
}
