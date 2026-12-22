#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;

struct PrefixedProject {
    root: tempfile::TempDir,
}

impl PrefixedProject {
    const CONTROLLER_PATH: &'static str = "server/controllers/ObjectsController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/s3/{bucket}')\n@Public\nclass ObjectsController {\n  @GetRoute\n  getObjects(@FromPath bucket) { return { listed: bucket }; }\n\n  @GetRoute('/{key...}')\n  getObject(@FromPath bucket, @FromPath key) { return { object: `${bucket}/${key}` }; }\n}\n";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const OK: &'static str = "HTTP/1.1 200";
    const NOT_FOUND: &'static str = "HTTP/1.1 404";
    const OBJECT_REQUEST: &'static str =
        "GET /s3/demo/photos/2026/a.bin HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const LIST_REQUEST: &'static str = "GET /s3/demo?list-type=2&encoding-type=url HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    const PAGE_REQUEST: &'static str =
        "GET /about HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn create() -> Self {
        let root = tempfile::tempdir().expect("project");
        let path = root.path().join(Self::CONTROLLER_PATH);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, Self::CONTROLLER).expect("controller");
        Self { root }
    }

    async fn answer(request: &str) -> String {
        let project = Self::create();
        let server =
            BackendServer::start(project.root.path(), kyckr::ServerKind::Development).await;
        let answer = server.exchange(request).await;
        server.stop().await;
        answer
    }
}

#[tokio::test]
async fn a_prefixed_path_style_object_request_reaches_its_route() {
    if !PrefixedProject::node_is_available() {
        return;
    }
    let answer = PrefixedProject::answer(PrefixedProject::OBJECT_REQUEST).await;
    assert!(answer.starts_with(PrefixedProject::OK), "{answer}");
    assert!(answer.contains("demo/photos/2026/a.bin"), "{answer}");
}

#[tokio::test]
async fn a_prefixed_bucket_listing_request_reaches_its_route() {
    if !PrefixedProject::node_is_available() {
        return;
    }
    let answer = PrefixedProject::answer(PrefixedProject::LIST_REQUEST).await;
    assert!(answer.starts_with(PrefixedProject::OK), "{answer}");
    assert!(answer.contains("listed"), "{answer}");
    assert!(answer.contains("demo"), "{answer}");
}

#[tokio::test]
async fn a_page_path_outside_the_prefix_is_not_a_bucket() {
    if !PrefixedProject::node_is_available() {
        return;
    }
    let answer = PrefixedProject::answer(PrefixedProject::PAGE_REQUEST).await;
    assert!(answer.starts_with(PrefixedProject::NOT_FOUND), "{answer}");
}
