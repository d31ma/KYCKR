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
    const OBJECT: &'static str = "@RequestRoute(\"/demo\")\n@Public\nclass ObjectController {\n  @GetRoute\n  getBucket() { return { side: \"objects\" }; }\n  @PostRoute\n  postObject() { return { stored: true }; }\n}\n";
    const APPLICATION_PATH: &'static str = "server/application.json";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const OK: &'static str = "HTTP/1.1 200";
    const NOT_FOUND: &'static str = "HTTP/1.1 404";
    const PAGE_REQUEST: &'static str =
        "GET /page HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const OBJECT_REQUEST: &'static str =
        "GET /demo HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const LISTED_HOST_REQUEST: &'static str =
        "GET /demo HTTP/1.1\r\nHost: objects.example.test\r\nConnection: close\r\n\r\n";
    const UNLISTED_HOST_REQUEST: &'static str =
        "GET /demo HTTP/1.1\r\nHost: other.example.test\r\nConnection: close\r\n\r\n";
    const FORBIDDEN: &'static str = "HTTP/1.1 403";
    const TOO_LARGE: &'static str = "HTTP/1.1 413";
    const MIDDLEWARE_PATH: &'static str = "middleware.js";
    const MIDDLEWARE: &'static str = "export class Middleware {\n  static after() {\n    return new Response(null, { status: 204, headers: { 'x-after': 'yes' } })\n  }\n}\n";
    const OTHER_SITE_POST: &'static str = "POST /demo HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://other.example.test\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
    const LARGE_POST_HEAD: &'static str = "POST /demo HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nConnection: close\r\n";
    const SECRET_REQUEST: &'static str = "GET /page HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Yckr-Backend-Secret: guessed\r\nConnection: close\r\n\r\n";
    const ORIGIN_CODE: &'static str = "KY2237";
    const HOST_CODE: &'static str = "KY2239";
    const CONFIG_CODE: &'static str = "KY2010";
    const MAX_BODY: usize = 64;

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
            r#"{{"server":{{"maxbody":{max}}},"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"],"hosts":["objects.example.test"]}}}}}}"#,
            max = Self::MAX_BODY
        )
    }

    fn large_post() -> String {
        let body = "x".repeat(Self::MAX_BODY * 2);
        format!(
            "{}Content-Length: {}\r\n\r\n{body}",
            Self::LARGE_POST_HEAD,
            body.len()
        )
    }

    fn twin_application(port: u16) -> String {
        format!(
            r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"],"hosts":["objects.example.test"]}},"mirror":{{"port":{port},"controllers":["PageController"],"hosts":["mirror.example.test"]}}}}}}"#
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
    assert!(
        unlisted.starts_with(ListenerProject::FORBIDDEN),
        "{unlisted}"
    );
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
    assert!(rendered.contains("listeners.objects.port"), "{rendered}");
}

async fn refused_start(application: &str) -> String {
    let project = ListenerProject::create(application);
    let failure = BackendServer::bind(project.root.path(), kyckr::ServerKind::Development)
        .await
        .expect_err("refused");
    failure.to_string()
}

#[tokio::test]
async fn a_listener_without_hosts_stops_the_start() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let rendered = refused_start(&format!(
        r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"]}}}}}}"#
    ))
    .await;
    assert!(rendered.contains("listeners.objects.hosts"), "{rendered}");
    assert!(
        rendered.contains(ListenerProject::CONFIG_CODE),
        "{rendered}"
    );
}

#[tokio::test]
async fn an_unknown_listener_setting_or_controller_stops_the_start() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let setting = refused_start(&format!(
        r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["ObjectController"],"hosts":["a.test"],"color":"x"}}}}}}"#
    ))
    .await;
    let controller = refused_start(&format!(
        r#"{{"listeners":{{"objects":{{"port":{port},"controllers":["MissingController"],"hosts":["a.test"]}}}}}}"#
    ))
    .await;
    assert!(setting.contains("listeners.objects.color"), "{setting}");
    assert!(controller.contains("MissingController"), "{controller}");
}

#[tokio::test]
async fn a_group_listener_refuses_a_change_from_another_site() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, ListenerProject::OTHER_SITE_POST).await;
    server.stop().await;
    assert!(answer.starts_with(ListenerProject::FORBIDDEN), "{answer}");
    assert!(answer.contains(ListenerProject::ORIGIN_CODE), "{answer}");
}

#[tokio::test]
async fn a_group_listener_keeps_the_body_limit() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, &ListenerProject::large_post()).await;
    server.stop().await;
    assert!(answer.starts_with(ListenerProject::TOO_LARGE), "{answer}");
}

#[tokio::test]
async fn a_group_listener_names_the_refused_host() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, ListenerProject::UNLISTED_HOST_REQUEST).await;
    server.stop().await;
    assert!(answer.contains(ListenerProject::HOST_CODE), "{answer}");
}

#[tokio::test]
async fn a_backend_secret_header_does_not_open_main_routes_on_a_group_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, ListenerProject::SECRET_REQUEST).await;
    server.stop().await;
    assert!(answer.starts_with(ListenerProject::NOT_FOUND), "{answer}");
}

#[tokio::test]
async fn the_app_middleware_runs_on_a_group_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let port = ListenerProject::free_port();
    let project = ListenerProject::create(&ListenerProject::group_application(port));
    ListenerProject::write(
        project.root.path(),
        ListenerProject::MIDDLEWARE_PATH,
        ListenerProject::MIDDLEWARE,
    );
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let answer = ListenerProject::on_group(port, ListenerProject::OBJECT_REQUEST).await;
    server.stop().await;
    assert!(answer.contains("x-after: yes"), "{answer}");
}

#[tokio::test]
async fn a_tree_without_listeners_serves_every_route_on_the_main_listener() {
    if !ListenerProject::node_is_available() {
        return;
    }
    let project = ListenerProject::create("{}");
    let server = BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
    let page = server.exchange(ListenerProject::PAGE_REQUEST).await;
    let object = server.exchange(ListenerProject::OBJECT_REQUEST).await;
    server.stop().await;
    assert!(page.starts_with(ListenerProject::OK), "{page}");
    assert!(object.starts_with(ListenerProject::OK), "{object}");
}
