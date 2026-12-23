#![allow(clippy::expect_used)]

use crate::outgoing_loopback::LoopbackProbe;
use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{BackendBinding, BackendLife, DevServer, ServerHost, ServerKind};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_source::application::ServerOverrides;

struct RuntimeProject;

impl RuntimeProject {
    const NODE: &'static str = "node";
    const GROUP: &'static str = "buckets";
    const FREE_PORT: u16 = 0;
    const TARGET: &'static str = "10.255.255.1";
    const TARGET_PORT: u16 = 9000;
    const GUARD_REFUSAL: &'static str = "403 ";
    const TUNNEL_REFUSAL: &'static str = "Proxy response (403)";
    const ADMIN_KEY: &'static str = "admin";
    const READER_KEY: &'static str = "reader";
    const ANSWER_DEADLINE: Duration = Duration::from_mins(2);
    const LIST_FILE: &'static str = "data/outgoing/buckets.json";
    const FILES: [(&'static str, &'static str); 5] = [
        ("server/roles/Admin.js", "export default class Admin {}\n"),
        ("server/roles/Reader.js", "export default class Reader {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key === 'admin') {\n      return { user: 'ops-admin', roles: ['Admin'] }\n    }\n    if (key === 'reader') {\n      return { user: 'plain-reader', roles: ['Reader'] }\n    }\n    return null\n  }\n}\n",
        ),
        (
            "server/controllers/HostsController.js",
            "@RequestRoute(\"/hosts\")\n@Allow(Admin)\nexport class HostsController {\n  /** @returns {Object[]} */\n  @PostRoute\n  @ChangesOutgoingHosts(\"buckets\")\n  postHosts(@FromBody hosts) {\n    return hosts\n  }\n}\n",
        ),
        (
            "server/controllers/ProbeController.js",
            "@RequestRoute('/probe')\n@Public\nexport class ProbeController {\n  @GetRoute\n  async get(@FromQuery('target') target) {\n    try {\n      const answer = await fetch(target, { signal: AbortSignal.timeout(3000) })\n      return `${answer.status} ${await answer.text()}`\n    } catch (error) {\n      return `failed ${this.#causes(error)}`\n    }\n  }\n\n  #causes(error) {\n    const parts = []\n    for (let reason = error; reason; reason = reason.cause) {\n      parts.push(String(reason))\n    }\n    return parts.join(' <- ')\n  }\n}\n",
        ),
    ];

    const JAVASCRIPT_CONTROLLER: &'static str = "server/controllers/HostsController.js";
    const GO_FILES: [(&'static str, &'static str); 5] = [
        (
            "server/models/Endpoint.go",
            "type Endpoint struct {\n\tHost string `json:\"host\"`\n\tPort int `json:\"port\"`\n}\n",
        ),
        (
            "server/models/Problem.go",
            "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
        ),
        (
            "server/errors/HostsLocked.go",
            "type HostsLocked struct{}\n\nfunc (failure *HostsLocked) Error() string { return \"locked\" }\n",
        ),
        (
            "server/controllers/HostsErrorHandler.go",
            "// @ErrorHandler\ntype HostsErrorHandler struct{}\n\n// @HandlesError\n// @ResponseStatus(409)\nfunc (handler *HostsErrorHandler) Locked(failure *HostsLocked) Problem {\n\treturn Problem{Code: \"hosts-locked\"}\n}\n",
        ),
        (
            "server/controllers/HostsController.go",
            "// @RequestRoute(\"/hosts\")\n// @Allow(Admin)\ntype HostsController struct{}\n\n// @PostRoute\n// @ChangesOutgoingHosts(\"buckets\")\nfunc (controller *HostsController) PostHosts(\n\t// @FromBody\n\thosts []Endpoint,\n) ([]Endpoint, error) {\n\treturn hosts, controller.failure(hosts)\n}\n\nfunc (controller *HostsController) failure(hosts []Endpoint) error {\n\tif hosts[0].Host == \"10.255.255.2\" {\n\t\treturn &HostsLocked{}\n\t}\n\treturn nil\n}\n",
        ),
    ];
    const LINK_LOCAL: &'static str = "169.254.10.20";
    const LOCKED_TARGET: &'static str = "10.255.255.2";

    fn create_go(service: u16) -> tempfile::TempDir {
        let root = Self::create(service);
        std::fs::remove_file(root.path().join(Self::JAVASCRIPT_CONTROLLER)).expect("removed");
        for (relative, source) in Self::GO_FILES {
            Self::write(&root.path().join(relative), source);
        }
        root
    }

    fn create(service: u16) -> tempfile::TempDir {
        Self::create_with(service, false)
    }

    fn create_with(service: u16, local: bool) -> tempfile::TempDir {
        Self::create_listing(service, local, &[])
    }

    fn create_listing(service: u16, local: bool, hosts: &[&str]) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, source) in Self::FILES {
            Self::write(&root.path().join(relative), source);
        }
        let mut group = serde_json::json!({
            "ports": [service],
            "networks": ["10.0.0.0/8"],
            "most": 4
        });
        if local {
            group["local"] = serde_json::Value::Bool(true);
        }
        let application = serde_json::json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "outgoing": { "hosts": hosts, "runtime": { Self::GROUP: group } }
        });
        Self::write(
            &root.path().join("server/application.json"),
            &application.to_string(),
        );
        root
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    async fn bind(root: &Path, allowed: &[&str]) -> Result<DevServer, kyckr::Failure> {
        let project = BackendServer::discover(root)?;
        let overrides = ServerOverrides {
            profiles: Vec::new(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(Self::FREE_PORT),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let floors = kyckr::OperatorFloors {
            runtime_hosts: allowed.iter().map(|group| (*group).to_owned()).collect(),
            ..kyckr::OperatorFloors::default()
        };
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application,
            secret: String::from(BackendServer::SECRET),
            port: Self::FREE_PORT,
            life: Arc::new(BackendLife::new()),
            floors,
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    async fn run(root: &Path) -> (u16, tokio::sync::oneshot::Sender<()>) {
        let server = Self::bind(root, &[Self::GROUP]).await.expect("bind");
        let port = server.address().port();
        let (stop, wait) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        (port, stop)
    }

    async fn send(port: u16, raw: String) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let raw = BackendServer::with_secret(&raw);
        stream.write_all(raw.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Self::ANSWER_DEADLINE, stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        String::from_utf8_lossy(&answer).into_owned()
    }

    async fn probe(port: u16) -> String {
        Self::probe_address(
            port,
            &format!("https://{}:{}/", Self::TARGET, Self::TARGET_PORT),
        )
        .await
    }

    async fn probe_target(port: u16, target: &str, service: u16) -> String {
        Self::probe_address(port, &format!("http://{target}:{service}/")).await
    }

    async fn probe_address(port: u16, address: &str) -> String {
        let raw = format!(
            "GET /probe?target={address} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        );
        let answer = Self::send(port, raw).await;
        Self::body(&answer)
    }

    fn body(answer: &str) -> String {
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
        serde_json::from_str::<String>(body).expect("text answer")
    }

    async fn change(port: u16, key: &str, body: &str) -> String {
        let raw = format!(
            "POST /hosts HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        Self::send(port, raw).await
    }

    fn list(host: &str, service: u16) -> String {
        serde_json::json!([{ "host": host, "port": service }]).to_string()
    }

    fn marked(host: &str, service: u16) -> String {
        serde_json::json!([{ "host": host, "port": service, "local": true }]).to_string()
    }

    async fn redirecting_service(host: &'static str) -> u16 {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("service");
        let port = listener.local_addr().expect("service address").port();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let mut request = vec![0_u8; 4096];
                let _read = stream.read(&mut request).await.expect("read");
                let answer = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://{host}:{port}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(answer.as_bytes()).await.expect("write");
            }
        });
        port
    }

    async fn loopback_service() -> u16 {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("service");
        let port = listener.local_addr().expect("service address").port();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let mut request = vec![0_u8; 4096];
                let _read = stream.read(&mut request).await.expect("read");
                let answer =
                    "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached";
                stream.write_all(answer.as_bytes()).await.expect("write");
            }
        });
        port
    }

    fn saved(root: &Path) -> Option<String> {
        std::fs::read_to_string(root.join(Self::LIST_FILE)).ok()
    }

    fn good() -> String {
        Self::list(Self::TARGET, Self::TARGET_PORT)
    }

    fn assert_refused_by_guard(body: &str) {
        let refused = body.starts_with(Self::GUARD_REFUSAL) || body.contains(Self::TUNNEL_REFUSAL);
        assert!(refused, "{body}");
    }

    fn assert_let_through(body: &str) {
        assert!(!body.starts_with(Self::GUARD_REFUSAL), "{body}");
        assert!(!body.contains(Self::TUNNEL_REFUSAL), "{body}");
    }
}

#[tokio::test]
async fn a_declared_group_without_the_operator_flag_does_not_start() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let root = RuntimeProject::create(443);
    let failure = RuntimeProject::bind(root.path(), &[])
        .await
        .map(drop)
        .expect_err("refused")
        .to_string();
    assert!(failure.contains("KY2220"), "{failure}");
    assert!(failure.contains("--allow-runtime-hosts"), "{failure}");
}

#[tokio::test]
async fn an_admin_adds_a_host_and_the_next_outgoing_call_goes_through_the_guard() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let root = RuntimeProject::create(RuntimeProject::TARGET_PORT);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    RuntimeProject::assert_refused_by_guard(&RuntimeProject::probe(port).await);
    let changed =
        RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &RuntimeProject::good()).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    let saved = RuntimeProject::saved(root.path()).expect("saved list");
    assert!(saved.contains(RuntimeProject::TARGET), "{saved}");
    RuntimeProject::assert_let_through(&RuntimeProject::probe(port).await);
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_caller_without_the_role_gets_403_and_nothing_changes() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let root = RuntimeProject::create(RuntimeProject::TARGET_PORT);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let good = RuntimeProject::good();
    let reader = RuntimeProject::change(port, RuntimeProject::READER_KEY, &good).await;
    assert!(reader.starts_with("HTTP/1.1 403"), "{reader}");
    let nobody = RuntimeProject::change(port, "wrong", &good).await;
    assert!(!nobody.starts_with("HTTP/1.1 200"), "{nobody}");
    assert_eq!(RuntimeProject::saved(root.path()), None);
    RuntimeProject::assert_refused_by_guard(&RuntimeProject::probe(port).await);
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_refused_list_answers_422_and_nothing_changes() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let service = RuntimeProject::TARGET_PORT;
    let root = RuntimeProject::create(service);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    for bad in [
        RuntimeProject::list("localhost", service),
        RuntimeProject::list("127.0.0.1", service),
        RuntimeProject::list("*.example.com", service),
        RuntimeProject::list("192.168.1.1", service),
        RuntimeProject::list("169.254.169.254", service),
        RuntimeProject::list(RuntimeProject::TARGET, 22),
        String::from(r#"[{"host":"10.255.255.1","port":"x"}]"#),
    ] {
        let answer = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &bad).await;
        assert!(answer.starts_with("HTTP/1.1 422"), "{bad}: {answer}");
        assert!(answer.contains("KY2221"), "{bad}: {answer}");
    }
    let object = RuntimeProject::change(
        port,
        RuntimeProject::ADMIN_KEY,
        r#"{"host":"10.255.255.1","port":9000}"#,
    )
    .await;
    assert!(!object.starts_with("HTTP/1.1 200"), "{object}");
    assert_eq!(RuntimeProject::saved(root.path()), None);
    RuntimeProject::assert_refused_by_guard(&RuntimeProject::probe(port).await);
    let _stopped = stop.send(());
}

#[tokio::test]
async fn the_changed_list_survives_a_restart() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let root = RuntimeProject::create(RuntimeProject::TARGET_PORT);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let changed =
        RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &RuntimeProject::good()).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    let _stopped = stop.send(());
    let (port, stop) = RuntimeProject::run(root.path()).await;
    RuntimeProject::assert_let_through(&RuntimeProject::probe(port).await);
    let _stopped = stop.send(());
}

#[tokio::test]
async fn an_admin_lists_one_marked_loopback_entry_and_only_that_entry_is_reached() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let service = RuntimeProject::loopback_service().await;
    let root = RuntimeProject::create_with(service, true);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let unmarked = RuntimeProject::list("127.0.0.1", service);
    let refused = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &unmarked).await;
    assert!(refused.starts_with("HTTP/1.1 422"), "{refused}");
    let metadata = RuntimeProject::marked("169.254.169.254", service);
    let refused = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &metadata).await;
    assert!(refused.starts_with("HTTP/1.1 422"), "{refused}");
    RuntimeProject::assert_refused_by_guard(
        &RuntimeProject::probe_target(port, "127.0.0.1", service).await,
    );
    let marked = RuntimeProject::marked("127.0.0.1", service);
    let changed = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &marked).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    let body = RuntimeProject::probe_target(port, "127.0.0.1", service).await;
    assert!(body.contains("reached"), "{body}");
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_marked_entry_is_refused_when_the_group_does_not_allow_marked_entries() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let service = RuntimeProject::loopback_service().await;
    let root = RuntimeProject::create_with(service, false);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let marked = RuntimeProject::marked("127.0.0.1", service);
    let refused = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &marked).await;
    assert!(refused.starts_with("HTTP/1.1 422"), "{refused}");
    assert!(refused.contains("KY2221"), "{refused}");
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_redirect_from_a_marked_entry_to_another_loopback_address_is_refused() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let service = RuntimeProject::redirecting_service("[::1]").await;
    let root = RuntimeProject::create_with(service, true);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let marked = RuntimeProject::marked("127.0.0.1", service);
    let changed = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &marked).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    RuntimeProject::assert_refused_by_guard(
        &RuntimeProject::probe_target(port, "127.0.0.1", service).await,
    );
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_redirect_from_a_marked_entry_to_a_listed_link_local_address_is_refused() {
    if !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let service = RuntimeProject::redirecting_service(RuntimeProject::LINK_LOCAL).await;
    let root = RuntimeProject::create_listing(service, true, &[RuntimeProject::LINK_LOCAL]);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let marked = RuntimeProject::marked("127.0.0.1", service);
    let changed = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &marked).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    RuntimeProject::assert_refused_by_guard(
        &RuntimeProject::probe_target(port, "127.0.0.1", service).await,
    );
    let _stopped = stop.send(());
}

#[tokio::test]
async fn a_go_route_that_returns_a_list_and_an_error_changes_the_hosts_only_without_an_error() {
    let go_is_available = Toolchain::checked("go", ProgramProbe::answers("go", "version"));
    if !go_is_available || !LoopbackProbe::available(RuntimeProject::NODE) {
        return;
    }
    let root = RuntimeProject::create_go(RuntimeProject::TARGET_PORT);
    let (port, stop) = RuntimeProject::run(root.path()).await;
    let changed =
        RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &RuntimeProject::good()).await;
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    let saved = RuntimeProject::saved(root.path()).expect("saved list");
    assert!(saved.contains(RuntimeProject::TARGET), "{saved}");
    let locked = RuntimeProject::list(RuntimeProject::LOCKED_TARGET, RuntimeProject::TARGET_PORT);
    let refused = RuntimeProject::change(port, RuntimeProject::ADMIN_KEY, &locked).await;
    assert!(refused.starts_with("HTTP/1.1 409"), "{refused}");
    assert!(refused.contains("hosts-locked"), "{refused}");
    assert_eq!(RuntimeProject::saved(root.path()), Some(saved));
    RuntimeProject::assert_let_through(&RuntimeProject::probe(port).await);
    let _stopped = stop.send(());
}
