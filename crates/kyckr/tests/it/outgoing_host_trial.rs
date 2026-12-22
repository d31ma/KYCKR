#![allow(clippy::expect_used)]

use crate::outgoing_loopback::LoopbackProbe;
use crate::support::backend_server::BackendServer;
use kyckr::{BackendBinding, BackendLife, DevServer, ServerHost, ServerKind};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, Semaphore};
use yckr_source::application::ServerOverrides;

pub(crate) struct HeldService {
    pub(crate) port: u16,
    asked: Arc<Notify>,
    released: Arc<Semaphore>,
}

impl HeldService {
    const ANSWER: &'static str =
        "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached";

    pub(crate) async fn start() -> Self {
        let listener = TcpListener::bind((TrialProject::LOOPBACK, 0))
            .await
            .expect("service");
        let service = Self {
            port: listener.local_addr().expect("service address").port(),
            asked: Arc::new(Notify::new()),
            released: Arc::new(Semaphore::new(0)),
        };
        let asked = Arc::clone(&service.asked);
        let released = Arc::clone(&service.released);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let mut request = vec![0_u8; 4096];
                let _read = stream.read(&mut request).await.expect("read");
                asked.notify_one();
                let _pass = released.acquire().await.expect("released");
                stream
                    .write_all(Self::ANSWER.as_bytes())
                    .await
                    .expect("write");
            }
        });
        service
    }

    pub(crate) fn release(&self) {
        self.released.add_permits(Semaphore::MAX_PERMITS / 2);
    }
}

pub(crate) struct TrialProject;

impl TrialProject {
    pub(crate) const GO: &'static str = "go";
    const LOOPBACK: &'static str = "127.0.0.1";
    pub(crate) const GROUP: &'static str = "buckets";
    const LIST_FILE: &'static str = "data/outgoing/buckets.json";
    pub(crate) const ANSWER_DEADLINE: Duration = Duration::from_mins(3);
    const FILES: [(&'static str, &'static str); 7] = [
        ("server/roles/Admin.go", "type Admin struct{}\n"),
        (
            "server/models/Caller.go",
            "type Caller struct {\n\tUser string `json:\"user\"`\n\tRoles []string `json:\"roles\"`\n}\n",
        ),
        (
            "server/models/Endpoint.go",
            "type Endpoint struct {\n\tHost string `json:\"host\"`\n\tPort int `json:\"port\"`\n\tLocal bool `json:\"local\"`\n}\n",
        ),
        (
            "server/controllers/AppIdentityProvider.go",
            "// @IdentityProvider\ntype AppIdentityProvider struct{}\n\nfunc (provider *AppIdentityProvider) Identify(\n\t// @FromHeader(\"x-key\")\n\tkey string,\n) *Caller {\n\treturn &Caller{User: key, Roles: []string{\"Admin\"}}\n}\n",
        ),
        (
            "server/controllers/HostsController.go",
            r#"import (
	"io"
	"strconv"
)

// @RequestRoute("/hosts")
// @Allow(Admin)
type HostsController struct{}

// @PostRoute("/{outcome}")
// @ChangesOutgoingHosts("buckets")
func (controller *HostsController) PostHosts(
	// @FromPath
	outcome string,
	// @FromBody
	host Endpoint,
) []Endpoint {
	client, err := OutgoingHosts{}.TryLocal("buckets", host.Host, host.Port)
	if err != nil {
		panic(err)
	}
	answer, err := client.Get("http://" + host.Host + ":" + strconv.Itoa(host.Port) + "/")
	if err != nil {
		panic(err)
	}
	defer answer.Body.Close()
	text, _ := io.ReadAll(answer.Body)
	if string(text) != "reached" {
		panic(string(text))
	}
	if outcome == "fail" {
		panic("the route failed after the trial")
	}
	if outcome == "leave" {
		return []Endpoint{}
	}
	return []Endpoint{host}
}
"#,
        ),
        (
            "server/controllers/PlainController.go",
            r#"// @RequestRoute("/plain")
// @Allow(Admin)
type PlainController struct{}

// @PostRoute
func (controller *PlainController) PostPlain(
	// @FromBody
	host Endpoint,
) string {
	_, err := OutgoingHosts{}.TryLocal("buckets", host.Host, host.Port)
	if err != nil {
		return "refused " + err.Error()
	}
	return "tried"
}
"#,
        ),
        (
            "server/controllers/ProbeController.go",
            r#"import (
	"io"
	"net/http"
)

// @RequestRoute("/probe")
// @Public
type ProbeController struct{}

// @GetRoute
func (controller *ProbeController) GetProbe(
	// @FromQuery("target")
	target string,
) string {
	answer, err := http.Get(target)
	if err != nil {
		return "failed " + err.Error()
	}
	defer answer.Body.Close()
	text, _ := io.ReadAll(answer.Body)
	return answer.Status + " " + string(text)
}
"#,
        ),
    ];

    pub(crate) fn create(service: u16) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, source) in Self::FILES {
            Self::write(&root.path().join(relative), source);
        }
        let application = serde_json::json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "constants": { "check": false },
            "visibility": { "check": false },
            "outgoing": { "runtime": { Self::GROUP: { "ports": [service], "local": true } } }
        });
        Self::write(
            &root.path().join("server/application.json"),
            &application.to_string(),
        );
        root
    }

    pub(crate) fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    pub(crate) async fn run(root: &Path) -> (u16, tokio::sync::oneshot::Sender<()>) {
        let server = Self::bind(root).await.expect("bind");
        let port = server.address().port();
        let (stop, wait) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        (port, stop)
    }

    pub(crate) async fn start_failure(root: &Path) -> String {
        Self::bind(root)
            .await
            .map(|_| ())
            .expect_err("the start is refused")
            .to_string()
    }

    async fn bind(root: &Path) -> Result<DevServer, kyckr::Failure> {
        let project = BackendServer::discover(root).expect("project");
        let overrides = ServerOverrides {
            profiles: Vec::new(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(0),
        };
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application: project
                .load_application_for_server(&overrides)
                .expect("application"),
            secret: String::from(BackendServer::SECRET),
            port: 0,
            life: Arc::new(BackendLife::new()),
            floors: kyckr::OperatorFloors {
                runtime_hosts: vec![Self::GROUP.to_owned()],
                ..kyckr::OperatorFloors::default()
            },
        };
        kyckr::cache::ensure_runtime().expect("cache");
        DevServer::bind_backend_for(&project, binding).await
    }

    async fn send(port: u16, raw: String) -> String {
        let mut stream = TcpStream::connect((Self::LOOPBACK, port))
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

    async fn post(port: u16, path: &str, service: u16) -> String {
        let body = serde_json::json!({ "host": Self::LOOPBACK, "port": service, "local": true })
            .to_string();
        let raw = format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: admin\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        Self::send(port, raw).await
    }

    pub(crate) async fn probe(port: u16, service: u16) -> String {
        let raw = format!(
            "GET /probe?target=http://127.0.0.1:{service}/ HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        );
        Self::send(port, raw).await
    }

    pub(crate) async fn assert_closed(port: u16, service: u16) {
        let probe = Self::probe(port, service).await;
        assert!(probe.contains("403 Forbidden"), "{probe}");
    }

    pub(crate) fn saved(root: &Path) -> Option<String> {
        std::fs::read_to_string(root.join(Self::LIST_FILE)).ok()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marked_go_route_tries_a_host_that_stays_closed_to_other_requests() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    let service = HeldService::start().await;
    let root = TrialProject::create(service.port);
    let (port, stop) = TrialProject::run(root.path()).await;
    let target = service.port;
    let change = tokio::spawn(async move { TrialProject::post(port, "/hosts/keep", target).await });
    tokio::time::timeout(TrialProject::ANSWER_DEADLINE, service.asked.notified())
        .await
        .expect("the trial reached the service");
    TrialProject::assert_closed(port, target).await;
    assert_eq!(TrialProject::saved(root.path()), None);
    service.release();
    let changed = change.await.expect("change");
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    let probe = TrialProject::probe(port, target).await;
    assert!(probe.contains("reached"), "{probe}");
    let _stopped = stop.send(());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tried_host_is_closed_again_when_the_route_fails_or_leaves_it_out() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    let service = HeldService::start().await;
    service.release();
    let root = TrialProject::create(service.port);
    let (port, stop) = TrialProject::run(root.path()).await;
    let failed = TrialProject::post(port, "/hosts/fail", service.port).await;
    assert!(failed.starts_with("HTTP/1.1 500"), "{failed}");
    service.asked.notified().await;
    assert_eq!(TrialProject::saved(root.path()), None);
    TrialProject::assert_closed(port, service.port).await;
    let left = TrialProject::post(port, "/hosts/leave", service.port).await;
    assert!(left.starts_with("HTTP/1.1 200"), "{left}");
    TrialProject::assert_closed(port, service.port).await;
    let _stopped = stop.send(());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_route_without_the_marker_cannot_try_a_host() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    let service = HeldService::start().await;
    service.release();
    let root = TrialProject::create(service.port);
    let (port, stop) = TrialProject::run(root.path()).await;
    let answer = TrialProject::post(port, "/plain", service.port).await;
    assert!(answer.contains("refused "), "{answer}");
    TrialProject::assert_closed(port, service.port).await;
    let _stopped = stop.send(());
}
