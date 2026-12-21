#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{BackendBinding, BackendLife, DevServer, Project, ServerHost, ServerKind};
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::sync::Arc;
use yckr_source::application::ServerOverrides;

struct BindingProject {
    _root: tempfile::TempDir,
    project: Project,
}

impl BindingProject {
    const CONTROLLER_PATH: &'static str = "server/controllers/HomeController.js";
    const CONTROLLER: &'static str = "@RequestRoute(\"/\")\n@Public\nclass HomeController {\n  @GetRoute\n  getHome() { return {}; }\n}\n";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const FREE_PORT: u16 = 0;
    const PORT_IN_USE: &'static str = "YC1302";
    const NOT_SERVED_YET: &'static str = "KY2214";
    const BODY_FILE_CONTROLLER: &'static str = "@RequestRoute(\"/\")\n@Public\nclass HomeController {\n  @PostRoute\n  postHome(@FromBodyFile upload) { return {}; }\n}\n";
    const HEAD_CONTROLLER: &'static str = "@RequestRoute(\"/\")\n@Public\nclass HomeController {\n  @HeadRoute\n  headHome() { return {}; }\n}\n";
    const FILE_ANSWER_CONTROLLER: &'static str = "@RequestRoute(\"/\")\n@Public\nclass HomeController {\n  @GetRoute\n  @FileAnswer(\"reports\")\n  getHome() { return \"a.txt\"; }\n}\n";

    async fn refusal(controller: &str) -> String {
        let project = Self::create_with(controller);
        let failure = project.bind(Self::FREE_PORT).await.expect_err("refused");
        failure.to_string()
    }

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn create() -> Self {
        Self::create_with(Self::CONTROLLER)
    }

    fn create_with(controller: &str) -> Self {
        let root = tempfile::tempdir().expect("project");
        let path = root.path().join(Self::CONTROLLER_PATH);
        std::fs::create_dir_all(path.parent().expect("controller folder"))
            .expect("controller folder");
        std::fs::write(path, controller).expect("controller");
        let project = BackendServer::discover(root.path()).expect("discovery");
        Self {
            _root: root,
            project,
        }
    }

    async fn bind(&self, port: u16) -> Result<DevServer, kyckr::Failure> {
        let overrides = ServerOverrides {
            profiles: Vec::new(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(port),
        };
        let application = self.project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application,
            secret: String::from(BackendServer::SECRET),
            port,
            life: Arc::new(BackendLife::new()),
            floors: kyckr::OperatorFloors::default(),
        };
        DevServer::bind_backend_for(&self.project, binding).await
    }
}

#[tokio::test]
async fn ephemeral_loopback_binding_reports_the_real_address() {
    if !BindingProject::node_is_available() {
        return;
    }
    let project = BindingProject::create();
    let server = project
        .bind(BindingProject::FREE_PORT)
        .await
        .expect("server");
    assert!(server.address().ip().is_loopback());
    assert_ne!(server.address().port(), BindingProject::FREE_PORT);
    server.run_until(async {}).await.expect("clean shutdown");
}

#[tokio::test]
async fn an_occupied_binding_has_a_stable_diagnostic() {
    if !BindingProject::node_is_available() {
        return;
    }
    let project = BindingProject::create();
    let occupied =
        TcpListener::bind((Ipv4Addr::LOCALHOST, BindingProject::FREE_PORT)).expect("listener");
    let port = occupied.local_addr().expect("address").port();
    let failure = project.bind(port).await.expect_err("occupied");
    let rendered = failure.to_string();
    assert!(rendered.contains(BindingProject::PORT_IN_USE), "{rendered}");
}

#[tokio::test]
async fn a_body_file_route_stops_the_start_and_names_the_marker() {
    if !BindingProject::node_is_available() {
        return;
    }
    let rendered = BindingProject::refusal(BindingProject::BODY_FILE_CONTROLLER).await;
    assert!(
        rendered.contains(BindingProject::NOT_SERVED_YET),
        "{rendered}"
    );
    assert!(rendered.contains("@FromBodyFile"), "{rendered}");
}

#[tokio::test]
async fn a_head_route_stops_the_start_and_names_the_marker() {
    if !BindingProject::node_is_available() {
        return;
    }
    let rendered = BindingProject::refusal(BindingProject::HEAD_CONTROLLER).await;
    assert!(
        rendered.contains(BindingProject::NOT_SERVED_YET),
        "{rendered}"
    );
    assert!(rendered.contains("@HeadRoute"), "{rendered}");
}

#[tokio::test]
async fn a_file_answer_route_stops_the_start_and_names_the_marker() {
    if !BindingProject::node_is_available() {
        return;
    }
    let rendered = BindingProject::refusal(BindingProject::FILE_ANSWER_CONTROLLER).await;
    assert!(
        rendered.contains(BindingProject::NOT_SERVED_YET),
        "{rendered}"
    );
    assert!(rendered.contains("@FileAnswer"), "{rendered}");
}
