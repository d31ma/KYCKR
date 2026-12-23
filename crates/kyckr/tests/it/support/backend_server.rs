#![allow(clippy::expect_used)]

use kyckr::{BackendSecret, DevServer, PreparedProject, Project, ServerHost, ServerKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_source::application::ServerOverrides;
use yckr_source::project::DiscoveryChecks;

struct TestChecks;

impl DiscoveryChecks for TestChecks {}

pub struct BackendServer {
    port: u16,
    stop: tokio::sync::oneshot::Sender<()>,
    running: tokio::task::JoinHandle<Result<(), kyckr::Failure>>,
}

impl BackendServer {
    pub const SECRET: &'static str = "backend-tests-secret";
    const FREE_PORT: u16 = 0;
    const ANSWER_DEADLINE: Duration = Duration::from_mins(2);
    const HEAD_END: &'static [u8] = b"\r\n\r\n";

    pub async fn start(root: &Path, kind: ServerKind) -> Self {
        let server = Self::bind(root, kind).await.expect("bind backend");
        let port = server.address().port();
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let running = tokio::spawn(server.run_until(async {
            let _ = stopped.await;
        }));
        Self {
            port,
            stop,
            running,
        }
    }

    pub fn discover(root: &Path) -> Result<Project, kyckr::Failure> {
        Ok(PreparedProject::discover(root, &TestChecks)?.into_project())
    }

    pub async fn bind(root: &Path, kind: ServerKind) -> Result<DevServer, kyckr::Failure> {
        let project = Self::discover(root)?;
        Self::bind_project_as(&project, kind).await
    }

    pub async fn bind_project(project: &Project) -> Result<DevServer, kyckr::Failure> {
        Self::bind_project_as(project, ServerKind::Development).await
    }

    pub async fn bind_project_as(
        project: &Project,
        kind: ServerKind,
    ) -> Result<DevServer, kyckr::Failure> {
        Self::bind_with_profiles(project, kind, &[]).await
    }

    pub async fn bind_with_profiles(
        project: &Project,
        kind: ServerKind,
        profiles: &[&str],
    ) -> Result<DevServer, kyckr::Failure> {
        let overrides = ServerOverrides {
            profiles: profiles.iter().map(|name| (*name).to_owned()).collect(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(Self::FREE_PORT),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        DevServer::bind_backend(project, kind, application, String::from(Self::SECRET)).await
    }

    #[must_use]
    pub fn with_secret(request: &str) -> String {
        let line = format!("{}: {}\r\n", BackendSecret::HEADER, Self::SECRET);
        request.replacen("\r\n", &format!("\r\n{line}"), 1)
    }

    pub fn socket_request(
        url: &str,
    ) -> Result<
        tokio_tungstenite::tungstenite::handshake::client::Request,
        tokio_tungstenite::tungstenite::Error,
    > {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
        let mut request = url.into_client_request()?;
        let secret = tokio_tungstenite::tungstenite::http::HeaderValue::from_static(Self::SECRET);
        request.headers_mut().insert(BackendSecret::HEADER, secret);
        Ok(request)
    }

    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    pub async fn exchange(&self, request: &str) -> String {
        Self::exchange_on(self.port, &Self::with_secret(request)).await
    }

    pub async fn exchange_on(port: u16, request: &str) -> String {
        Self::exchange_at((Ipv4Addr::LOCALHOST, port).into(), request).await
    }

    pub async fn exchange_at(address: SocketAddr, request: &str) -> String {
        let mut socket = TcpStream::connect(address).await.expect("connect");
        socket.write_all(request.as_bytes()).await.expect("request");
        let mut response = Vec::new();
        tokio::time::timeout(Self::ANSWER_DEADLINE, socket.read_to_end(&mut response))
            .await
            .expect("response deadline")
            .expect("response");
        String::from_utf8(response).expect("UTF-8 response")
    }

    pub async fn head(&self, request: &str) -> String {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("connect");
        socket
            .write_all(Self::with_secret(request).as_bytes())
            .await
            .expect("request");
        let mut head = Vec::new();
        let mut byte = [0_u8; 1];
        while !head.ends_with(Self::HEAD_END) {
            tokio::time::timeout(Self::ANSWER_DEADLINE, socket.read_exact(&mut byte))
                .await
                .expect("head deadline")
                .expect("head byte");
            head.push(byte[0]);
        }
        String::from_utf8_lossy(&head).into_owned()
    }

    pub async fn stop(self) {
        self.stop.send(()).expect("stop");
        self.running.await.expect("task").expect("shutdown");
    }
}
