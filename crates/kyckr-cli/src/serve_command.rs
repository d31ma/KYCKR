use crate::backend_access::BackendAccess;
use crate::backend_checks::BackendChecks;
use crate::backend_control::BackendControl;
use crate::life_lines::LifeLines;
use crate::serve_options::ServeOptions;
use kyckr::{
    BackendBinding, BackendLife, BackendSecret, DevServer, Failure, PreparedProject, ServerHost,
    ServerKind,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use yckr_cli::ProjectRoot;
use yckr_cli::control::{ControlLink, StopReason, StopRequest};
use yckr_cli::shutdown::{LongRunningCommand, ShutdownSignals};
use yckr_contracts::{PRODUCT_VERSION, ProductState};
use yckr_source::application::ServerOverrides;

pub struct ServeCommand;

impl ServeCommand {
    const FREE_PORT: u16 = 0;

    pub async fn execute(project: &Path, options: &ServeOptions) -> Result<(), Failure> {
        let signals = ShutdownSignals::install(LongRunningCommand::Serve);
        let life = Arc::new(BackendLife::new());
        let reason = Arc::new(OnceLock::new());
        let stop = StopRequest::new();
        let source = Arc::new(BackendControl::new(Arc::clone(&life)));
        let control = ControlLink::start(
            BackendControl::COMMAND,
            options.control.clone(),
            source,
            stop.sender(),
        )
        .await?;
        let root = ProjectRoot::resolve(project)?;
        let (access, secret) = BackendAccess::open(&root, options.key_file.as_deref())?;
        let server = Self::bind(&root, options, &secret, Arc::clone(&life)).await?;
        let address = server.address();
        access.publish(address, &secret)?;
        life.ready_at(address);
        Self::announce(address);
        let lines = LifeLines::watch(Arc::clone(&life));
        let outcome = server
            .run_until_with_grace(Self::stopped(
                signals,
                stop,
                Arc::clone(&life),
                Arc::clone(&reason),
            ))
            .await;
        let withdrawn = access.withdraw();
        control.finish().await;
        lines.abort();
        Self::ended(reason.get().copied(), outcome.and(withdrawn))
    }

    async fn stopped(
        signals: ShutdownSignals,
        stop: StopRequest,
        life: Arc<BackendLife>,
        reason: Arc<OnceLock<StopReason>>,
    ) -> Option<Duration> {
        let grace = tokio::select! {
            () = signals.wait() => None,
            asked = stop.asked() => Some(Self::noted(asked, &reason)),
        };
        life.enter(ProductState::Stopping);
        grace
    }

    fn noted(asked: StopReason, reason: &OnceLock<StopReason>) -> Duration {
        let _kept = reason.set(asked);
        asked.grace()
    }

    fn ended(reason: Option<StopReason>, result: Result<(), Failure>) -> Result<(), Failure> {
        let input_ended = reason.is_some_and(StopReason::input_ended);
        if [input_ended, result.is_ok()] == [true, true] {
            std::process::exit(StopReason::INPUT_ENDED_EXIT);
        }
        result
    }

    async fn bind(
        root: &Path,
        options: &ServeOptions,
        secret: &BackendSecret,
        life: Arc<BackendLife>,
    ) -> Result<DevServer, Failure> {
        let project = PreparedProject::discover(root, &BackendChecks)?.into_project();
        let host = ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let port = options.port.unwrap_or(Self::FREE_PORT);
        let overrides = ServerOverrides {
            profiles: options.profiles.clone(),
            host: Some(host),
            port: Some(port),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let binding = BackendBinding {
            kind: Self::kind(options.production),
            application,
            secret: secret.text().to_owned(),
            port,
            life,
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    fn kind(production: bool) -> ServerKind {
        if production {
            return ServerKind::Production;
        }
        ServerKind::Development
    }

    fn announce(address: SocketAddr) {
        eprintln!("yckr: kyckr {PRODUCT_VERSION} ready at {address}, waiting for a frontend");
    }
}
