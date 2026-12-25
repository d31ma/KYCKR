use crate::cli_http_method::CliHttpMethod;
use crate::header_argument::HeaderArgument;
use clap::Subcommand;
use kyckr::KyckrCode;
use kyckr::{
    ApplicationConfig, EnvironmentPolicy, Failure, HandlerCancellation, HandlerSource,
    HandlerSupervisor, HandlerSupervisorOptions, RouteInvocation,
};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use yckr_cli::platform_signals::PlatformSignals;
use yckr_cli::{CliFailure, CommandWords};
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerRequest, HttpMethod};

#[derive(Debug, Subcommand)]
pub enum HandlerCommand {
    #[command(
        about = "Invoke one handler through Handler Protocol v2",
        long_about = "Invoke one handler through Handler Protocol v2.\n\nFor an annotated controller, the command binds @FromPath, @FromQuery, @FromHeader, @FromCookie and @FromBody arguments with the same code as the server, from --target (or --route when there is no --target), --header and --body. A value that does not match its model gets the same 400 answer as the server, and the controller does not run. A plain Handler gets the request without arguments.\n\nThis is a local operator tool. It does not run the identity provider, the route access rules (@Public, @SignedIn, @Allow) or the root middleware, so it can call routes that the server would refuse. It has no identity to give, so a route method with a @FromIdentity parameter does not run here: the command answers 400 with the part `identity`."
    )]
    Invoke {
        #[arg(help = "Project-relative controller or worker source file")]
        source: PathBuf,
        #[arg(help = "KYCKR project root", long, default_value = ".")]
        project: PathBuf,
        #[arg(
            help = "Canonical route supplied to the handler",
            long,
            default_value = "/"
        )]
        route: String,
        #[arg(
            help = "Concrete request target with an optional query, for example /items/42?limit=3; the matching route is found from it",
            long,
            conflicts_with = "route"
        )]
        target: Option<String>,
        #[arg(help = "Uppercase HTTP method", long, value_enum, ignore_case = true, default_value_t = CliHttpMethod::Get)]
        method: CliHttpMethod,
        #[arg(
            help = "Stable request correlation identifier",
            long,
            default_value = "cli_request"
        )]
        request_id: String,
        #[arg(help = "Optional UTF-8 request body", long)]
        body: Option<String>,
        #[arg(
            help = "Repeated Handler Protocol header in `name=value` form",
            long = "header"
        )]
        headers: Vec<HeaderArgument>,
        #[arg(help = "Complete invocation deadline in milliseconds", long, default_value_t = 30_000, value_parser = clap::value_parser!(u64).range(1..=300_000))]
        timeout_ms: u64,
        #[arg(
            help = "Environment variable the handler may inherit; kyckr's own TAC_*, TACHYON_*, YON_* and proxy variables are refused",
            long = "allow-env"
        )]
        allow_environment: Vec<String>,
        #[arg(
            help = "Decorator-capable JavaScript executable name or path (node, or bun when only Bun is installed)",
            long
        )]
        javascript_runtime: Option<PathBuf>,
        #[arg(help = "`CPython` executable name or path", long)]
        python_runtime: Option<PathBuf>,
        #[arg(help = "Ruby executable name or path", long)]
        ruby_runtime: Option<PathBuf>,
    },
}

impl HandlerCommand {
    const TERMINATED_EXIT: i32 = 143;
    const TERMINATED_CODE: u16 = 2115;

    pub async fn execute(&self, words: CommandWords) -> Result<(), Failure> {
        let signals = PlatformSignals::listen()?;
        let Self::Invoke {
            source,
            project,
            method,
            ..
        } = self;
        let (source, application) = HandlerSource::discover_with_application(project, source)?;
        if source.streams_method(HttpMethod::from(*method)) {
            return Err(CliFailure::coded(
                KyckrCode::from_number(2006),
                "handler invoke cannot represent a multi-frame generator response.",
                format!(
                    "Use {} preview or {} start and request this method over HTTP/SSE.",
                    words.both, words.both
                ),
            ));
        }
        let supervisor = self.supervisor(application)?;
        let request = self.request();
        let (cancellation, terminated) = Self::cancellation(signals);
        let answered = Box::pin(RouteInvocation::new(&source, &supervisor).invoke(
            request,
            self.target(),
            &cancellation,
        ))
        .await;
        Self::note_child_terminated(&answered, &terminated);
        Self::exit_when_terminated(&terminated);
        let response = answered?;
        let stdout = std::io::stdout();
        let mut lock = stdout.lock();
        if serde_json::to_writer_pretty(&mut lock, &response).is_err() {
            return Ok(());
        }
        let _newline_result = writeln!(lock);
        Ok(())
    }

    #[must_use]
    pub fn project(&self) -> &Path {
        let Self::Invoke { project, .. } = self;
        project
    }

    fn supervisor(&self, application: ApplicationConfig) -> Result<HandlerSupervisor, Failure> {
        let Self::Invoke {
            allow_environment,
            javascript_runtime,
            python_runtime,
            ruby_runtime,
            timeout_ms,
            ..
        } = self;
        let environment = EnvironmentPolicy::from_operator_names(allow_environment.clone())?;
        let mut options = HandlerSupervisorOptions::from_application(application)?;
        let runtimes = &mut options.runtimes;
        if let Some(javascript_runtime) = javascript_runtime {
            runtimes.javascript.clone_from(javascript_runtime);
        }
        if let Some(python_runtime) = python_runtime {
            runtimes.python.clone_from(python_runtime);
        }
        if let Some(ruby_runtime) = ruby_runtime {
            runtimes.ruby.clone_from(ruby_runtime);
        }
        options.default_timeout = Duration::from_millis(*timeout_ms);
        options.environment = environment;
        HandlerSupervisor::new(options)
    }

    fn target(&self) -> Option<&str> {
        let Self::Invoke { target, .. } = self;
        target.as_deref()
    }

    fn request(&self) -> HandlerRequest {
        let Self::Invoke {
            request_id,
            route,
            method,
            timeout_ms,
            headers,
            body,
            ..
        } = self;
        let mut request =
            HandlerRequest::route(request_id.clone(), route.clone(), HttpMethod::from(*method));
        request.deadline_ms = Some(*timeout_ms);
        for header in headers {
            request
                .headers
                .entry(header.name.clone())
                .or_default()
                .push(header.value.clone());
        }
        request.body = body.as_ref().map(|data| HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: data.clone(),
        });
        request
    }

    fn cancellation(mut signals: PlatformSignals) -> (HandlerCancellation, Arc<AtomicBool>) {
        let cancellation = HandlerCancellation::default();
        let terminated = Arc::new(AtomicBool::new(false));
        let signal = cancellation.clone();
        let seen = Arc::clone(&terminated);
        tokio::spawn(async move {
            let terminate = signals.terminate_requested().await;
            seen.store(terminate, Ordering::SeqCst);
            signal.cancel();
        });
        (cancellation, terminated)
    }

    fn note_child_terminated<T>(answered: &Result<T, Failure>, terminated: &AtomicBool) {
        terminated.fetch_or(Self::is_terminate(answered), Ordering::SeqCst);
    }

    fn is_terminate<T>(answered: &Result<T, Failure>) -> bool {
        answered
            .as_ref()
            .err()
            .is_some_and(Self::only_terminate_code)
    }

    fn only_terminate_code(failure: &Failure) -> bool {
        failure
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.number())
            .eq([Self::TERMINATED_CODE])
    }

    fn exit_when_terminated(terminated: &AtomicBool) {
        if terminated.load(Ordering::SeqCst) {
            std::process::exit(Self::TERMINATED_EXIT);
        }
    }
}
