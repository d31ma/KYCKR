use crate::backend_access::BackendAccess;
use crate::backend_control::BackendControl;
use crate::life_lines::LifeLines;
use crate::old_setting_names::OldSettingNames;
use crate::project_rule_pass::ProjectRulePass;
use crate::serve_options::ServeOptions;
use crate::start_up_cut::StartUpCut;
use crate::stop_watch::StopWatch;
use kyckr::{
    BackendBinding, BackendLife, BackendSecret, CompilerGroups, DevServer, Failure, OperatorFloors,
    ServerHost, ServerKind,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use yckr_cli::ProjectRoot;
use yckr_cli::control::{ControlLink, StopReason, StopRequest};
use yckr_cli::forced_exit_hooks::ForcedExitHooks;
use yckr_cli::shutdown::{LongRunningCommand, ShutdownSignals};
use yckr_contracts::PRODUCT_VERSION;
use yckr_source::application::ServerOverrides;

pub struct ServeCommand;

impl ServeCommand {
    const FREE_PORT: u16 = 0;

    pub async fn execute(project: &Path, options: &ServeOptions) -> Result<(), Failure> {
        let signals = ShutdownSignals::install(LongRunningCommand::Serve);
        ForcedExitHooks::add(CompilerGroups::end_all);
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
        let watch = StopWatch::start(signals, stop, Arc::clone(&life), Arc::clone(&reason));
        let root = ProjectRoot::resolve(project)?;
        let (access, secret) = BackendAccess::open(&root, options.key_file.as_deref())?;
        let bind = Self::bind(&root, options, &secret, Arc::clone(&life));
        let started = StartUpCut::race(bind, &watch).await?;
        let outcome = Self::serve_started(started, &access, &secret, &life, &watch).await;
        control.finish().await;
        Self::ended(reason.get().copied(), outcome)
    }

    async fn serve_started(
        started: Option<DevServer>,
        access: &BackendAccess,
        secret: &BackendSecret,
        life: &Arc<BackendLife>,
        watch: &StopWatch,
    ) -> Result<(), Failure> {
        let Some(server) = started else {
            return Ok(());
        };
        let address = server.address();
        access.publish(address, secret)?;
        let ready = life.ready_at(address);
        Self::run_when_ready(server, ready, access, life, watch).await
    }

    async fn run_when_ready(
        server: DevServer,
        ready: bool,
        access: &BackendAccess,
        life: &Arc<BackendLife>,
        watch: &StopWatch,
    ) -> Result<(), Failure> {
        if !ready {
            return access.withdraw();
        }
        Self::announce(server.address());
        Self::announce_listeners(&server.listener_lines());
        let lines = LifeLines::watch(Arc::clone(life));
        let outcome = server.run_until_with_grace(watch.grace()).await;
        let withdrawn = access.withdraw();
        lines.abort();
        outcome.and(withdrawn)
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
        OldSettingNames::warn(root);
        let project = ProjectRulePass::check(root)?;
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
            floors: OperatorFloors {
                isolation: options.isolation_floor.clone(),
                egress: options.egress_floor.clone(),
                runtime_hosts: options.runtime_hosts.clone(),
            },
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    fn kind(production: bool) -> ServerKind {
        if production {
            return ServerKind::Production;
        }
        ServerKind::Development
    }

    fn announce_listeners(lines: &[String]) {
        for line in lines {
            eprintln!("yckr: kyckr {line}");
        }
    }

    fn announce(address: SocketAddr) {
        eprintln!("yckr: kyckr {PRODUCT_VERSION} ready at {address}, waiting for a frontend");
    }
}
