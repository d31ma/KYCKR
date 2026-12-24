mod access_verdict;
mod application_hosts;
use crate::KyckrCode;
use yckr_serve::after_decision;
mod backend_binding;
mod backend_call;
mod backend_guard;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod backend_guard_tests;
mod backend_life;
mod built_in_answer;
mod built_in_case;
mod built_in_request;
mod check_answer;
mod client_address;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod client_address_tests;
mod controller_dispatch;
mod dispatch;
mod dispatch_route;
use yckr_serve::event_stream;
mod body_file_route;
mod event_ids;
mod file_route;
mod found_route;
mod group_door;
mod group_listeners;
mod handler_event_bridge;
mod handler_stream_end;
mod header_aliases;
#[cfg(test)]
mod header_aliases_tests;
mod header_check;
mod identity_answer;
mod identity_mismatch;
mod invocation_log;
mod life_view;
mod lingering_listener;
mod lingering_stream;
mod listener_group;
mod listener_groups;
mod listener_settings;
mod middleware;
mod operator_floors;
mod origin_check;
use yckr_serve::middleware_outcome;
mod protocol_request;
mod route_admission;
mod route_guard;
mod route_invocation;
mod server_job;
mod server_jobs;
mod server_kind;
use yckr_serve::server_listener;
use yckr_serve::server_response;
mod job_answer;
mod job_caller;
#[cfg(test)]
mod job_caller_tests;
mod job_error;
mod job_input;
mod job_listing;
mod job_route;
mod job_runner;
mod jobs_answer;
mod outgoing_hosts_answer;
#[cfg(test)]
mod outgoing_hosts_answer_tests;
mod outgoing_hosts_route;
#[cfg(test)]
#[allow(clippy::expect_used)]
mod outgoing_hosts_route_tests;
mod server_runtime;
mod shared_path_mark;
mod socket_dispatch;
mod status_answer;
mod streamed_answer;
mod topic_admission;
mod topic_failure;
mod topic_files;
mod topic_hub;
mod topic_replay;
mod topic_state;
mod topic_stream;
mod topic_tailer;
mod utils;
mod worker_hosts;
mod worker_job;
mod worker_runner;

pub use backend_binding::BackendBinding;
pub use backend_life::BackendLife;
pub use life_view::LifeView;
pub use operator_floors::OperatorFloors;
pub use route_invocation::RouteInvocation;
pub use server_kind::ServerKind;

use crate::backend_secret::BackendSecret;
use crate::handler::{HandlerSupervisor, RuntimeRequirements};
use crate::{Failure, Project};
use access_verdict::AccessVerdict;
use axum::Router;
use axum::serve::ListenerExt;
use built_in_answer::BuiltInAnswer;
use built_in_case::BuiltInCase;
use built_in_request::BuiltInRequest;
use check_answer::CheckAnswer;
use dispatch::Dispatch;
use dispatch_route::DispatchRoute;
pub(crate) use event_stream::EventStream;
use found_route::FoundRoute;
use group_listeners::GroupListeners;
use handler_event_bridge::HandlerEventBridge;
use identity_answer::IdentityAnswer;
use identity_mismatch::IdentityMismatch;
use invocation_log::InvocationLog;
use job_runner::JobRunner;
use lingering_listener::LingeringListener;
use listener_groups::ListenerGroups;
use middleware::Middleware;
pub(crate) use middleware_outcome::MiddlewareOutcome;
use protocol_request::ProtocolRequest;
use route_admission::RouteAdmission;
pub(crate) use route_guard::RouteGuard;
pub(crate) use server_listener::ServerListener;
pub(crate) use server_response::ServerResponse;
use server_runtime::BackgroundPlan;
pub(crate) use server_runtime::ProducerTasks;
pub(crate) use server_runtime::ServerRuntime;
use std::future::{Future, IntoFuture};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::time::Instant;
use topic_admission::TopicAdmission;
use topic_failure::TopicFailure;
use topic_files::TopicFiles;
pub(crate) use topic_hub::TopicHub;
use topic_replay::TopicReplay;
use topic_state::{TopicRecord, TopicState};
use topic_stream::TopicStream;
use topic_tailer::TopicTailer;
use tower_http::services::ServeDir;
use worker_runner::WorkerRunner;
use yckr_core::failure::diagnostic;
use yckr_serve::header_names::HeaderNames;
use yckr_serve::server_drain::ServerDrain;

pub struct DevServer {
    listener: Option<TcpListener>,
    application: Option<Router>,
    address: SocketAddr,
    groups: GroupListeners,
    runtime: ServerRuntime,
    _backend_root: tempfile::TempDir,
}

impl std::fmt::Debug for DevServer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DevServer")
            .field("address", &self.address)
            .field("background_started", &self.runtime.started())
            .finish_non_exhaustive()
    }
}

impl DevServer {
    const SERVER_NAME: &'static str = "backend server";
    const LOOPBACK: [u8; 4] = [127, 0, 0, 1];
    const EPHEMERAL_PORT: u16 = 0;

    pub async fn bind_backend(
        project: &Project,
        kind: ServerKind,
        application: crate::ApplicationConfig,
        secret: String,
    ) -> Result<Self, Failure> {
        let secret = Arc::new(BackendSecret::from_text(secret));
        let supervisor = Self::supervisor(project, kind, application).await?;
        Self::bind_with_supervisor(project, supervisor, secret).await
    }

    pub async fn bind_backend_for(
        project: &Project,
        binding: BackendBinding,
    ) -> Result<Self, Failure> {
        let secret = Arc::new(BackendSecret::from_text(binding.secret));
        let supervisor = Self::supervisor_with_floor(
            project,
            binding.kind,
            binding.application,
            &binding.floors,
        )
        .await?;
        let mut server =
            Self::bind_with_supervisor_on(project, supervisor, Arc::clone(&secret), binding.port)
                .await?;
        server.application = server
            .application
            .take()
            .map(|router| status_answer::StatusAnswer::router(secret, binding.life).merge(router));
        Ok(server)
    }

    async fn supervisor(
        project: &Project,
        kind: ServerKind,
        application: crate::ApplicationConfig,
    ) -> Result<Arc<HandlerSupervisor>, Failure> {
        Self::supervisor_with_floor(project, kind, application, &OperatorFloors::default()).await
    }

    async fn supervisor_with_floor(
        project: &Project,
        kind: ServerKind,
        application: crate::ApplicationConfig,
        floors: &OperatorFloors,
    ) -> Result<Arc<HandlerSupervisor>, Failure> {
        let runtime = outgoing_hosts_route::OutgoingHostsRoute::check(
            application.handler_json(),
            &floors.runtime_hosts,
            project.root(),
        )?;
        let hosts = application_hosts::ApplicationHosts::declared(&application);
        let policy = crate::HandlerSupervisorOptions {
            shows_error_text: kind == ServerKind::Development,
            ..crate::HandlerSupervisorOptions::from_application(application)?
        };
        floors.check(&policy)?;
        let supervisor = Arc::new(HandlerSupervisor::new(policy)?);
        supervisor
            .guard_outgoing_requests(hosts, kind == ServerKind::Production, runtime)
            .await?;
        Ok(supervisor)
    }

    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    #[must_use]
    pub fn listener_lines(&self) -> Vec<String> {
        self.groups.ready_lines()
    }

    pub async fn run_until<F>(self, shutdown: F) -> Result<(), Failure>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.run_until_with_grace(async move {
            shutdown.await;
            None
        })
        .await
    }

    pub async fn run_until_with_grace<F>(mut self, shutdown: F) -> Result<(), Failure>
    where
        F: Future<Output = Option<Duration>> + Send + 'static,
    {
        self.runtime.start();
        let parts = self.listener.take().zip(self.application.take());
        self.serve_parts(parts, shutdown).await
    }

    fn scheduled_workers(
        project: &crate::handler::PreparedProject,
        application: &crate::ApplicationConfig,
    ) -> Vec<(
        crate::project::ScheduledWorker,
        crate::handler::HandlerSource,
    )> {
        if application.runs_scheduled_workers() {
            return project
                .workers()
                .iter()
                .map(|worker| (worker.clone(), project.source(worker.source()).clone()))
                .collect();
        }
        eprintln!(
            "Scheduled workers are off (server.workers is false): {} @Schedule worker(s) will not run.",
            project.workers().len()
        );
        Vec::new()
    }

    #[cfg(test)]
    async fn bind_backend_with_supervisor(
        project: &Project,
        supervisor: Arc<HandlerSupervisor>,
    ) -> Result<Self, Failure> {
        let secret = Arc::new(BackendSecret::from_text(String::from("test-secret")));
        Self::bind_with_supervisor(project, supervisor, secret).await
    }

    async fn bind_with_supervisor(
        project: &Project,
        supervisor: Arc<HandlerSupervisor>,
        secret: Arc<BackendSecret>,
    ) -> Result<Self, Failure> {
        Self::bind_with_supervisor_on(project, supervisor, secret, Self::EPHEMERAL_PORT).await
    }

    async fn bind_with_supervisor_on(
        project: &Project,
        supervisor: Arc<HandlerSupervisor>,
        secret: Arc<BackendSecret>,
        port: u16,
    ) -> Result<Self, Failure> {
        let prepared = Self::prepared_off_thread(project.clone()).await?;
        let requirements = RuntimeRequirements::from_sources(prepared.invocation_sources());
        supervisor.preflight(&requirements).await?;
        let routes = DispatchRoute::discover(&prepared);
        let groups = ListenerGroups::read(
            supervisor.application().handler_json(),
            &[port, supervisor.application().port().unwrap_or_default()],
        )?;
        groups.check_known(&routes)?;
        job_route::JobRoute::check(
            routes.iter().map(|route| route.mapping.as_ref()),
            prepared.project().jobs(),
            supervisor.application(),
        )?;
        outgoing_hosts_route::OutgoingHostsRoute::check_routes(
            routes.iter().map(|route| route.mapping.as_ref()),
            supervisor.runtime_hosts(),
        )?;
        outgoing_hosts_route::OutgoingHostsRoute::check_workers(
            prepared.workers(),
            supervisor.runtime_hosts(),
        )?;
        let body_files = body_file_route::BodyFileRoute::start(
            routes.iter().map(|route| route.mapping.as_ref()),
            supervisor.application(),
        )?;
        let long_calls = body_file_route::BodyFileRoute::long_calls(
            routes.iter().map(|route| route.mapping.as_ref()),
            supervisor.application(),
        )?;
        let file_roots = file_route::FileRoute::roots(supervisor.application().handler_json())?;
        file_route::FileRoute::check(
            routes.iter().map(|route| route.mapping.as_ref()),
            &file_roots,
        )?;
        let jobs = job_route::JobRoute::runner(&prepared, &supervisor, project.root())?;
        let empty = tempfile::tempdir().map_err(|error| Self::backend_folder_failure(&error))?;
        let (listener, address) =
            ServerListener::bind(Self::LOOPBACK.into(), port, Self::SERVER_NAME).await?;
        let middleware = prepared.middleware().cloned().map(Arc::new);
        let identity = prepared.identity_provider().cloned().map(Arc::new);
        let topic_folder =
            crate::handler::TopicFolder::prepare(&project.capability(), supervisor.application())?;
        let runtime = ServerRuntime::new(BackgroundPlan {
            supervisor: Arc::clone(&supervisor),
            workers: Self::scheduled_workers(&prepared, supervisor.application()),
            jobs: jobs.clone(),
            topics: crate::handler::TopicDeliveries::with_folder(
                topic_folder.clone(),
                &supervisor,
                prepared.invocation_sources(),
            ),
        });
        let topic_hub = TopicHub::open(topic_folder, &runtime)?;
        let dispatch_state = Dispatch {
            routes: Arc::new(groups.main_routes(&routes)),
            supervisor: Arc::clone(&supervisor),
            files: Self::empty_files(empty.path()),
            middleware,
            identity,
            topic_hub,
            topics: Arc::new(project.topics().clone()),
            sockets: socket_dispatch::SocketHub::default(),
            cancellation: runtime.cancellation.clone(),
            stopping: runtime.stopping.clone(),
            producers: runtime.producers.clone(),
            file_roots,
            body_files,
            long_calls,
            jobs,
        };
        let group_listeners = GroupListeners::bind(
            &groups,
            &routes,
            &dispatch_state,
            supervisor.application().trusted_proxies(),
        )
        .await?;
        let application = dispatch_state.into_backend_router(secret);
        Ok(Self {
            listener: Some(listener),
            application: Some(application),
            address,
            groups: group_listeners,
            runtime,
            _backend_root: empty,
        })
    }

    fn empty_files(root: &Path) -> ServeDir {
        ServeDir::new(root)
            .append_index_html_on_directories(true)
            .precompressed_br()
            .precompressed_gzip()
    }

    async fn prepared_off_thread(
        project: Project,
    ) -> Result<crate::handler::PreparedProject, Failure> {
        let prepared =
            tokio::task::spawn_blocking(move || crate::handler::PreparedProject::prepare(project))
                .await;
        prepared.unwrap_or_else(|error| Err(Self::prepare_step_failure(&error)))
    }

    fn prepare_step_failure(error: &tokio::task::JoinError) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(1302),
            format!("The backend server's handler preparation stopped: {error}"),
            None,
            None,
        ))
    }

    fn backend_folder_failure(error: &std::io::Error) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(1302),
            format!("Cannot create the backend server's empty page folder: {error}"),
            None,
            None,
        ))
    }

    async fn serve_parts<F>(
        mut self,
        parts: Option<(TcpListener, Router)>,
        shutdown: F,
    ) -> Result<(), Failure>
    where
        F: Future<Output = Option<Duration>> + Send + 'static,
    {
        if let Some((listener, application)) = parts {
            return self.serve_and_stop(listener, application, shutdown).await;
        }
        self.runtime
            .shutdown_until(Instant::now() + ServerDrain::SHUTDOWN)
            .await;
        Err(Failure::one(diagnostic(
            KyckrCode::from_number(1303),
            "Development server ownership was already consumed.",
            Some(String::from(
                "Bind a new development server before serving.",
            )),
            None,
        )))
    }

    async fn serve_and_stop<F>(
        &mut self,
        listener: TcpListener,
        application: Router,
        shutdown: F,
    ) -> Result<(), Failure>
    where
        F: Future<Output = Option<Duration>> + Send + 'static,
    {
        let groups = std::mem::take(&mut self.groups).serve(&self.runtime.cancellation);
        let served = Self::serve_until_shutdown(
            listener,
            application,
            &self.runtime,
            ServerDrain::drain_grace(None),
            shutdown,
        )
        .await;
        self.runtime.cancellation.cancel();
        Self::join_groups(groups).await;
        self.runtime
            .shutdown_until(Instant::now() + ServerDrain::SHUTDOWN)
            .await;
        ServerListener::served_result(served)
    }

    async fn join_groups(groups: Vec<tokio::task::JoinHandle<()>>) {
        let joined = futures_util::future::join_all(groups);
        let _ = tokio::time::timeout(ServerDrain::SHUTDOWN, joined).await;
    }

    async fn serve_until_shutdown<F>(
        listener: TcpListener,
        application: Router,
        runtime: &ServerRuntime,
        grace: Duration,
        shutdown: F,
    ) -> Option<std::io::Result<()>>
    where
        F: Future<Output = Option<Duration>>,
    {
        let draining = runtime.cancellation.clone();
        let served = axum::serve(
            LingeringListener::new(listener).tap_io(|_stream| {}),
            application.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            draining.cancelled().await;
        })
        .into_future();
        tokio::pin!(served);
        tokio::pin!(shutdown);
        tokio::select! {
            result = &mut served => Some(result),
            asked = &mut shutdown => Self::drain(&mut served, runtime, asked.unwrap_or(grace)).await,
            () = runtime.cancellation.cancelled() => Self::drain(&mut served, runtime, grace).await,
        }
    }

    async fn drain<S>(
        served: &mut S,
        runtime: &ServerRuntime,
        grace: Duration,
    ) -> Option<std::io::Result<()>>
    where
        S: Future<Output = std::io::Result<()>> + Unpin,
    {
        runtime.producers.close();
        runtime.cancellation.cancel();
        let drained = tokio::time::timeout(grace, &mut *served).await.ok();
        if drained.is_some() {
            return drained;
        }
        runtime.stopping.cancel();
        tokio::time::timeout(ServerRuntime::WORKER_CANCELLATION_SETTLE, served)
            .await
            .ok()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use crate::KyckrCode;

    use super::{
        DevServer, InvocationLog, ProducerTasks, ServerResponse, ServerRuntime, TopicFailure,
        TopicHub, TopicState, TopicStream, TopicTailer,
    };
    use crate::handler::{HandlerRuntimePrograms, HandlerSupervisor, HandlerSupervisorOptions};
    use crate::{Failure, Project};
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use std::fs;
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use tempfile::TempDir;
    use tokio_util::sync::CancellationToken;
    use yckr_core::failure::diagnostic;
    use yckr_serve::server_drain::ServerDrain;
    use yckr_source::project::{DiscoveryChecks, ProjectDiscovery};

    struct NoPageChecks;

    impl DiscoveryChecks for NoPageChecks {}

    fn topic_project(root: &Path) -> Arc<cap_std::fs::Dir> {
        Arc::new(
            cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority())
                .expect("topic project capability"),
        )
    }

    fn topic_folder(root: &Path) -> crate::handler::TopicFolder {
        crate::handler::TopicFolder::resolve_for_tests(topic_project(root), None)
            .expect("topic folder")
    }

    fn topic_hub(root: &Path) -> (TopicHub, CancellationToken, ProducerTasks) {
        let cancellation = CancellationToken::new();
        let producers = ProducerTasks::new();
        let hub = TopicHub::new(topic_folder(root), cancellation.clone(), producers.clone())
            .expect("topic hub");
        (hub, cancellation, producers)
    }

    fn topic_directory(root: &Path) -> PathBuf {
        let directory = root.join(TopicHub::DIRECTORY);
        fs::create_dir_all(&directory).expect("topic directory");
        directory
    }

    fn replay_length(topic: &TopicState) -> usize {
        topic.replay.lock().expect("replay").len()
    }

    async fn wait_until(description: &str, mut condition: impl FnMut() -> bool) {
        tokio::time::timeout(Duration::from_secs(1), async {
            while !condition() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect(description);
    }

    fn append_record(path: &Path, record: &[u8]) {
        fs::OpenOptions::new()
            .append(true)
            .open(path)
            .expect("append log")
            .write_all(record)
            .expect("append record");
    }

    fn topic_request(uri: &str, last_event_id: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder().uri(uri);
        if let Some(last_event_id) = last_event_id {
            builder = builder.header("last-event-id", last_event_id);
        }
        builder.body(Body::empty()).expect("request")
    }

    fn runtime_without_plan() -> ServerRuntime {
        ServerRuntime {
            jobs: None,
            supervisor: Arc::new(
                HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor"),
            ),
            cancellation: CancellationToken::new(),
            stopping: CancellationToken::new(),
            tasks: tokio::task::JoinSet::new(),
            producers: ProducerTasks::new(),
            plan: None,
        }
    }

    #[tokio::test]
    async fn topic_hub_reuses_one_tailer_and_preserves_replay_order() {
        let root = tempfile::tempdir().expect("topic root");
        let directory = topic_directory(root.path());
        let log = directory.join("orders.jsonl");
        fs::write(&log, "{\"value\":1}\n{\"value\":2}\n").expect("initial log");
        let (hub, cancellation, producers) = topic_hub(root.path());
        let (topic, first) = hub
            .subscribe("orders", "127.0.0.1")
            .expect("first subscriber");
        let (_same, second) = hub
            .subscribe("orders", "127.0.0.1")
            .expect("second subscriber");
        wait_until("tailer read", || replay_length(&topic) == 2).await;
        {
            let replay = topic.replay.lock().expect("replay");
            assert_eq!(replay[0].0, 0);
            assert!(replay[0].1.contains("data: {\"value\":1}"));
            assert_eq!(replay[1].0, 1);
            assert!(replay[1].1.contains("data: {\"value\":2}"));
        }
        assert_eq!(producers.len(), 1, "one physical tailer per topic");
        let retained = directory.join("orders-retained.jsonl");
        fs::rename(&log, &retained).expect("retain opened inode");
        fs::write(&log, "{\"planted\":true}\n").expect("replacement log");
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(replay_length(&topic), 2, "path replacement was followed");
        append_record(&retained, b"{\"value\":3}\n");
        wait_until("hot append", || replay_length(&topic) == 3).await;
        drop((first, second));
        cancellation.cancel();
        tokio::time::sleep(Duration::from_millis(100)).await;
        producers.reap_finished();
        assert_eq!(producers.len(), 0, "tailer settled after shutdown");
    }

    #[tokio::test]
    async fn topic_hub_enforces_per_topic_admission() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, _producers) = topic_hub(root.path());
        let mut admissions = Vec::new();
        for client in 0..TopicHub::MAX_SUBSCRIBERS_PER_TOPIC {
            let client = client.to_string();
            admissions.push(hub.subscribe("bounded", &client).expect("within limit").1);
        }
        assert!(hub.subscribe("bounded", "late").is_err());
        drop(admissions);
        cancellation.cancel();
    }

    #[tokio::test]
    async fn one_client_cannot_take_every_topic_stream() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, _producers) = topic_hub(root.path());
        let mut admissions = Vec::new();
        for _ in 0..TopicHub::MAX_SUBSCRIBERS_PER_CLIENT {
            admissions.push(
                hub.subscribe("crowded", "10.0.0.1")
                    .expect("within limit")
                    .1,
            );
        }
        assert!(hub.subscribe("crowded", "10.0.0.1").is_err());
        let (_state, other) = hub
            .subscribe("crowded", "10.0.0.2")
            .expect("another client");
        admissions.pop();
        let (_state, again) = hub
            .subscribe("crowded", "10.0.0.1")
            .expect("a closed stream frees its slot");
        drop((admissions, other, again));
        cancellation.cancel();
    }

    #[tokio::test]
    async fn topic_hub_retires_more_than_the_active_topic_limit_sequentially() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, producers) = topic_hub(root.path());
        for index in 0..(TopicHub::MAX_ACTIVE_TOPICS * 3) {
            let name = format!("topic-{index}");
            let (_, admission) = hub
                .subscribe(&name, "127.0.0.1")
                .expect("sequential admission");
            drop(admission);
            assert!(hub.topics.lock().expect("topics").is_empty());
        }
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                producers.reap_finished();
                if producers.is_empty() {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("retired tailers settled");
        assert_eq!(hub.subscribers.load(Ordering::Acquire), 0);
        cancellation.cancel();
    }

    #[tokio::test]
    async fn topic_hub_concurrent_resubscribe_keeps_the_current_generation() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, _producers) = topic_hub(root.path());
        let (first_state, first) = hub
            .subscribe("race", "127.0.0.1")
            .expect("first subscriber");
        let (ready_sender, ready_receiver) = tokio::sync::oneshot::channel();
        let (release_sender, release_receiver) = tokio::sync::oneshot::channel();
        let other_hub = hub.clone();
        let subscriber = tokio::spawn(async move {
            let (state, admission) = other_hub
                .subscribe("race", "127.0.0.1")
                .expect("resubscriber");
            assert!(ready_sender.send(state).is_ok(), "state receiver");
            let _ = release_receiver.await;
            drop(admission);
        });
        let second_state = ready_receiver.await.expect("resubscriber ready");
        assert!(Arc::ptr_eq(&first_state, &second_state));
        drop(first);
        let current = hub.topics.lock().expect("topics").get("race").cloned();
        assert!(current.is_some_and(|state| Arc::ptr_eq(&state, &second_state)));
        release_sender.send(()).expect("release subscriber");
        subscriber.await.expect("resubscriber task");
        assert!(hub.topics.lock().expect("topics").is_empty());

        let (replacement, replacement_admission) = hub
            .subscribe("race", "127.0.0.1")
            .expect("replacement generation");
        assert!(!Arc::ptr_eq(&first_state, &replacement));
        assert_eq!(replay_length(&replacement), 0);
        drop(replacement_admission);
        cancellation.cancel();
    }

    #[tokio::test]
    async fn topic_hub_marks_a_slow_subscriber_lagged_without_growing_its_queue() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, _producers) = topic_hub(root.path());
        let (topic, _admission) = hub.subscribe("slow", "127.0.0.1").expect("subscriber");
        let mut receiver = topic.sender.subscribe();
        for position in 0..=TopicHub::BROADCAST_RECORDS as u64 {
            let _ = topic.sender.send((position, String::from("frame"), false));
        }
        assert!(matches!(
            receiver.recv().await,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_))
        ));
        cancellation.cancel();
    }

    #[test]
    fn topic_open_rejects_oversize_and_non_regular_inputs() {
        let root = tempfile::tempdir().expect("topic root");
        let topics = topic_directory(root.path());
        let file = fs::File::create(topics.join("oversized.jsonl")).expect("oversized file");
        file.set_len(TopicHub::MAX_LOG_BYTES + 1)
            .expect("oversized length");
        let (hub, _, _) = topic_hub(root.path());
        assert!(hub.files.open_file("oversized").is_err());
        fs::create_dir(topics.join("directory.jsonl")).expect("non-regular topic");
        assert!(hub.files.open_file("directory").is_err());
    }

    #[test]
    fn topic_records_are_canonical_json_and_cannot_inject_sse_fields() {
        assert_eq!(
            TopicTailer::frame(7, " {\"value\":1} \r\n").expect("CRLF JSON"),
            "id: 7\ndata: {\"value\":1}\n\n"
        );
        assert_eq!(
            TopicTailer::frame(8, "{\"text\":\"event: forged\\nid: 99\\nretry: 0\"}\n")
                .expect("escaped controls remain JSON"),
            "id: 8\ndata: {\"text\":\"event: forged\\nid: 99\\nretry: 0\"}\n\n"
        );
        for invalid in [
            "\n",
            "not-json\n",
            "event: forged\n",
            "id: 99\n",
            "retry: 0\n",
            "{\"value\":1}\rforged\n",
            "{\"value\":1}",
        ] {
            assert!(
                TopicTailer::frame(9, invalid).is_err(),
                "accepted {invalid:?}"
            );
        }
        assert!(
            TopicTailer::frame(0, "1\n")
                .expect("first")
                .starts_with("id: 0\n")
        );
        assert!(
            TopicTailer::frame(1, "2\n")
                .expect("second")
                .starts_with("id: 1\n")
        );
    }

    #[test]
    fn topic_error_frames_are_terminal_topic_events() {
        let error = TopicFailure::error_frame(
            "TY_TOPIC_SLOW_SUBSCRIBER",
            "Topic subscriber was too slow.",
            "Reconnect without an explicit cursor.",
        );
        assert!(error.starts_with("event: topic-error\ndata: "));
        assert!(!error.starts_with("event: error\n"));
        assert!(!error.contains("KY2107"));
        let payload = error
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .expect("error payload");
        let payload: serde_json::Value = serde_json::from_str(payload).expect("canonical JSON");
        assert_eq!(payload["category"], "topic");
        assert_eq!(payload["code"], "TY_TOPIC_SLOW_SUBSCRIBER");
        assert_eq!(payload["terminal"], true);
        assert!(payload["message"].is_string());
        assert!(payload["guidance"].is_string());
    }

    #[tokio::test]
    async fn topic_hub_malformed_json_is_terminal_sanitized_and_not_replayed_as_data() {
        let root = tempfile::tempdir().expect("topic root");
        let topics = topic_directory(root.path());
        fs::write(
            topics.join("hostile.jsonl"),
            "event: forged\nid: 99\nretry: 0\n",
        )
        .expect("hostile topic");
        let (hub, cancellation, producers) = topic_hub(root.path());
        let (state, admission) = hub.subscribe("hostile", "127.0.0.1").expect("subscription");
        tokio::time::timeout(Duration::from_secs(1), async {
            while replay_length(&state) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("terminal record");
        {
            let replay = state.replay.lock().expect("replay");
            assert_eq!(replay.len(), 1);
            assert!(replay[0].2, "record was not terminal");
            assert_eq!(
                replay[0].1,
                TopicFailure::error_frame(
                    "TY_TOPIC_INVALID_JSON",
                    "Topic record is not valid JSON.",
                    "Repair the NDJSON record before reconnecting.",
                )
            );
            assert!(!replay[0].1.contains("forged"));
        }
        drop(admission);
        cancellation.cancel();
        tokio::time::sleep(Duration::from_millis(20)).await;
        producers.reap_finished();
        assert_eq!(producers.len(), 0);
    }

    fn fill_replay_past_capacity(state: &TopicState) -> u64 {
        let last = TopicHub::REPLAY_RECORDS as u64 + 2;
        for position in 0..=last {
            let frame = format!("id: {position}\ndata: {position}\n\n");
            state.retain_frame(position, frame, false);
        }
        last
    }

    fn assert_evicted_cursors_are_stale(state: &TopicState) {
        let explicit_stale = topic_request("/.tachyon/topics/cursor?position=2", None);
        assert_eq!(TopicStream::requested_position(&explicit_stale), Some(2));
        assert!(state.replay_snapshot(Some(2)).cursor_gap);

        let header_stale = topic_request("/.tachyon/topics/cursor?position=99", Some("1"));
        assert_eq!(TopicStream::requested_position(&header_stale), Some(2));
        assert!(state.replay_snapshot(Some(2)).cursor_gap);
    }

    fn assert_retained_cursors_replay(state: &TopicState, oldest: u64, last: u64) {
        let covered = state.replay_snapshot(Some(oldest));
        assert_eq!(covered.resume, oldest);
        assert!(!covered.cursor_gap);
        assert_eq!(covered.frames.first().expect("oldest").0, oldest);
        assert!(
            covered
                .frames
                .windows(2)
                .all(|pair| pair[0].0 + 1 == pair[1].0)
        );

        let current_request =
            topic_request(&format!("/.tachyon/topics/cursor?position={last}"), None);
        assert_eq!(
            TopicStream::requested_position(&current_request),
            Some(last)
        );
        let current = state.replay_snapshot(Some(last));
        assert!(!current.cursor_gap);
        let positions = current
            .frames
            .iter()
            .map(|frame| frame.0)
            .collect::<Vec<_>>();
        assert_eq!(positions, [last]);

        let future_position = last + 10;
        let future_request = topic_request(
            &format!("/.tachyon/topics/cursor?position={future_position}"),
            None,
        );
        assert_eq!(
            TopicStream::requested_position(&future_request),
            Some(future_position)
        );
        let future = state.replay_snapshot(Some(future_position));
        assert!(!future.cursor_gap);
        assert!(future.frames.is_empty());
    }

    fn assert_cursorless_requests_start_at_the_floor(state: &TopicState, oldest: u64) {
        let last_event = topic_request("/.tachyon/topics/cursor", Some("2"));
        assert_eq!(TopicStream::requested_position(&last_event), Some(oldest));

        let cursorless = topic_request("/.tachyon/topics/cursor", None);
        assert_eq!(TopicStream::requested_position(&cursorless), None);
        let floor = state.replay_snapshot(None);
        assert_eq!(floor.resume, oldest);
        assert!(!floor.cursor_gap);
        assert_eq!(floor.frames.first().expect("floor").0, oldest);
    }

    async fn stale_cursor_body(cancellation: &CancellationToken) -> String {
        use tokio::io::AsyncReadExt as _;

        let (writer, mut reader) = tokio::io::duplex(1024);
        TopicStream::close_stale_cursor(writer, cancellation.clone()).await;
        let mut body = String::new();
        reader.read_to_string(&mut body).await.expect("closed body");
        body
    }

    #[tokio::test]
    async fn topic_replay_floor_rejects_only_evicted_cursors_and_closes_once() {
        let root = tempfile::tempdir().expect("topic root");
        let (hub, cancellation, _producers) = topic_hub(root.path());
        let (state, admission) = hub.subscribe("cursor", "127.0.0.1").expect("subscription");
        let last = fill_replay_past_capacity(&state);
        let oldest = 3;

        assert_evicted_cursors_are_stale(&state);
        assert_retained_cursors_replay(&state, oldest, last);
        assert_cursorless_requests_start_at_the_floor(&state, oldest);

        let body = stale_cursor_body(&cancellation).await;
        assert_eq!(
            body,
            TopicFailure::error_frame(
                "TY_TOPIC_CURSOR_STALE",
                "Topic cursor is no longer available.",
                "Close this subscription and reconnect without an explicit cursor.",
            )
        );
        assert_eq!(body.matches("event: topic-error").count(), 1);
        assert_eq!(state.subscribers.load(Ordering::Acquire), 1);
        drop(admission);
        cancellation.cancel();
    }

    #[cfg(unix)]
    #[test]
    fn topic_open_never_follows_a_symlink() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().expect("topic root");
        let outside = root.path().join("outside.jsonl");
        fs::write(&outside, "{\"canary\":true}\n").expect("outside");
        let topics = topic_directory(root.path());
        symlink(&outside, topics.join("topic.jsonl")).expect("topic symlink");
        let (hub, _, _) = topic_hub(root.path());
        assert!(hub.files.open_file("topic").is_err());
    }

    #[cfg(unix)]
    fn assert_ancestor_symlink_is_rejected(outside: &Path) {
        use std::os::unix::fs::symlink;

        let linked_data = tempfile::tempdir().expect("linked project");
        symlink(outside, linked_data.path().join("data")).expect("data link");
        let error = TopicHub::new(
            topic_folder(linked_data.path()),
            CancellationToken::new(),
            ProducerTasks::new(),
        )
        .err()
        .expect("ancestor symlink rejected");
        assert!(!error.contains("sentinel"));
    }

    #[cfg(unix)]
    fn assert_root_swap_keeps_the_owned_topics(outside: &Path) {
        use std::io::Read as _;
        use std::os::unix::fs::symlink;

        let root_parent = tempfile::tempdir().expect("root parent");
        let root = root_parent.path().join("project");
        let topics = topic_directory(&root);
        fs::write(topics.join("orders.jsonl"), "{\"owned\":true}\n").expect("owned");
        let (hub, _, _) = topic_hub(&root);
        fs::rename(&root, root_parent.path().join("retained")).expect("root swap");
        fs::create_dir_all(root.join("data")).expect("planted data");
        symlink(outside, root.join(TopicHub::DIRECTORY)).expect("planted topics");
        let mut opened = hub
            .files
            .open_file("orders")
            .expect("capability open")
            .expect("owned topic");
        let mut content = String::new();
        opened.read_to_string(&mut content).expect("read owned");
        assert_eq!(content, "{\"owned\":true}\n");
        assert!(!content.contains("sentinel"));
    }

    #[cfg(unix)]
    fn assert_root_swap_keeps_missing_topics_missing(outside: &Path) {
        use std::os::unix::fs::symlink;

        let missing_parent = tempfile::tempdir().expect("missing parent");
        let missing_root = missing_parent.path().join("project");
        fs::create_dir(&missing_root).expect("missing root");
        let (missing_hub, _, _) = topic_hub(&missing_root);
        fs::rename(&missing_root, missing_parent.path().join("retained")).expect("swap missing");
        fs::create_dir_all(missing_root.join("data")).expect("planted ancestor");
        symlink(outside, missing_root.join(TopicHub::DIRECTORY)).expect("planted missing topics");
        let opened = missing_hub.files.open_file("secret").expect("safe missing");
        assert!(opened.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn topic_capabilities_reject_ancestor_symlinks_and_ignore_root_swaps() {
        let outside = tempfile::tempdir().expect("outside");
        fs::write(outside.path().join("secret.jsonl"), "{\"sentinel\":true}\n").expect("sentinel");
        assert_ancestor_symlink_is_rejected(outside.path());
        assert_root_swap_keeps_the_owned_topics(outside.path());
        assert_root_swap_keeps_missing_topics_missing(outside.path());
    }

    #[tokio::test]
    async fn a_background_task_panic_is_contained_by_the_owned_runtime() {
        let mut runtime = runtime_without_plan();
        runtime.tasks.spawn(async {
            panic!("background panic canary");
        });
        tokio::task::yield_now().await;
        runtime
            .shutdown_until(tokio::time::Instant::now() + ServerDrain::SHUTDOWN)
            .await;
        assert!(runtime.tasks.is_empty());
    }

    #[tokio::test]
    async fn shutdown_lets_in_flight_requests_finish_within_the_grace() {
        let runtime = runtime_without_plan();
        let mut served = Box::pin(async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            Ok::<(), std::io::Error>(())
        });
        let drained = DevServer::drain(&mut served, &runtime, Duration::from_secs(5)).await;
        assert!(matches!(drained, Some(Ok(()))));
        assert!(
            runtime.cancellation.is_cancelled(),
            "streams and sockets close"
        );
        assert!(
            !runtime.stopping.is_cancelled(),
            "handlers are not cancelled"
        );
    }

    #[tokio::test]
    async fn shutdown_cancels_requests_that_outlive_the_grace() {
        let runtime = runtime_without_plan();
        let stopping = runtime.stopping.clone();
        let mut served = Box::pin(async move {
            stopping.cancelled().await;
            Ok::<(), std::io::Error>(())
        });
        let started = Instant::now();
        let drained = DevServer::drain(&mut served, &runtime, Duration::from_millis(50)).await;
        assert!(matches!(drained, Some(Ok(()))));
        assert!(runtime.stopping.is_cancelled());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    struct DropCanary(Arc<AtomicBool>);

    impl Drop for DropCanary {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    async fn ignore_cancellation(canary: DropCanary) {
        let _held = &canary;
        std::future::pending::<()>().await;
    }

    #[tokio::test]
    async fn abort_settlement_drops_both_task_registries_before_shutdown_returns() {
        let background_dropped = Arc::new(AtomicBool::new(false));
        let producer_dropped = Arc::new(AtomicBool::new(false));
        let mut runtime = runtime_without_plan();
        let background_canary = DropCanary(Arc::clone(&background_dropped));
        runtime.tasks.spawn(ignore_cancellation(background_canary));
        let producer_canary = DropCanary(Arc::clone(&producer_dropped));
        assert!(
            runtime
                .producers
                .spawn(ignore_cancellation(producer_canary))
        );
        tokio::task::yield_now().await;

        let started = Instant::now();
        runtime
            .shutdown_until(tokio::time::Instant::now() + ServerRuntime::ABORT_SETTLEMENT)
            .await;
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(background_dropped.load(Ordering::SeqCst));
        assert!(producer_dropped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn draining_many_ready_tasks_yields_to_the_current_thread_timer() {
        let yielded = Arc::new(AtomicBool::new(false));
        let marker = Arc::clone(&yielded);
        let marker_task = tokio::spawn(async move {
            tokio::task::yield_now().await;
            marker.store(true, Ordering::SeqCst);
        });
        let mut runtime = runtime_without_plan();
        for _ in 0..1_024 {
            runtime.tasks.spawn(async {});
            assert!(runtime.producers.spawn(async {}));
        }
        tokio::task::yield_now().await;
        runtime
            .shutdown_until(tokio::time::Instant::now() + ServerDrain::SHUTDOWN)
            .await;
        marker_task.await.expect("marker task");
        assert!(yielded.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn completed_producer_records_are_reaped_while_admission_remains_open() {
        let producers = ProducerTasks::new();
        let cancellation = CancellationToken::new();
        let reaper = tokio::spawn(ProducerTasks::reap_producer_tasks(
            producers.clone(),
            cancellation.clone(),
        ));
        for _ in 0..512 {
            assert!(producers.spawn(async {}));
        }
        assert!(producers.spawn(async { panic!("producer panic canary") }));
        tokio::time::timeout(Duration::from_secs(1), async {
            while !producers.is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("completed response tasks are continuously reaped");
        assert!(producers.spawn(async {}), "admission remains open");
        tokio::time::timeout(Duration::from_secs(1), async {
            while !producers.is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("post-baseline task is reaped");
        cancellation.cancel();
        reaper.await.expect("producer reaper settles");
    }

    fn worker_project(
        application: &str,
    ) -> (
        TempDir,
        crate::handler::PreparedProject,
        crate::ApplicationConfig,
    ) {
        let root = tempfile::tempdir().expect("project");
        fs::create_dir_all(root.path().join("server/workers")).expect("workers");
        fs::write(
            root.path().join("server/workers/reconcile.js"),
            "@Schedule({\"fixedDelaySeconds\":60})\nexport class Handler {\n  static POST() {\n  }\n}\n",
        )
        .expect("worker");
        fs::write(root.path().join("server/application.json"), application).expect("application");
        fs::create_dir_all(root.path().join("client/pages")).expect("pages");
        fs::write(root.path().join("client/pages/tac.html"), "<main></main>").expect("page");
        let project = crate::handler::PreparedProject::discover(root.path(), &NoPageChecks)
            .expect("project discovery");
        let config = crate::ApplicationConfig::load(root.path()).expect("application config");
        (root, project, config)
    }

    #[test]
    fn the_server_keeps_its_schedule_workers_by_default() {
        let (_root, project, config) = worker_project("{}");
        assert_eq!(DevServer::scheduled_workers(&project, &config).len(), 1);
    }

    #[test]
    fn the_server_keeps_its_schedule_workers_when_workers_is_true() {
        let (_root, project, config) = worker_project(r#"{"server":{"workers":true}}"#);
        assert_eq!(DevServer::scheduled_workers(&project, &config).len(), 1);
    }

    #[test]
    fn the_server_drops_its_schedule_workers_when_workers_is_false() {
        let (_root, project, config) = worker_project(r#"{"server":{"workers":false}}"#);
        assert_eq!(project.workers().len(), 1);
        assert!(DevServer::scheduled_workers(&project, &config).is_empty());
    }

    #[test]
    fn invocation_failure_events_are_correlatable_and_redacted() {
        let failure = Failure::one(diagnostic(
            KyckrCode::from_number(2101),
            "secret-canary from process stderr",
            Some(String::from("secret-canary recovery detail")),
            None,
        ));
        for operation in ["handler", "middleware", "middleware.after"] {
            let event = InvocationLog::failure_event(
                operation,
                "0ABC123DEFG",
                Some("javascript"),
                &failure,
            );
            assert!(event.contains(r#""event":"handler.invocation_failed""#));
            assert!(event.contains(&format!(r#""operation":"{operation}""#)));
            assert!(event.contains(r#""request_id":"0ABC123DEFG""#));
            assert!(event.contains(r#""diagnostic_codes":["KY2101"]"#));
            assert!(!event.contains("runtime_family"));
            assert!(!event.contains("failure_kind"));
            assert!(!event.contains("secret-canary"));
        }
    }

    #[test]
    fn a_handler_failure_event_names_its_route_and_handler_file() {
        let root = tempfile::tempdir().expect("project");
        let relative = "server/workers/report.js";
        fs::create_dir_all(root.path().join("server/workers")).expect("workers");
        fs::write(
            root.path().join(relative),
            "export class Handler {\n  static async POST() { return {} }\n}\n",
        )
        .expect("handler");
        let source =
            crate::handler::HandlerSource::discover(root.path(), relative).expect("source");
        let request = yckr_contracts::HandlerRequest::route(
            "0ABC123DEFG",
            "/items/{id}",
            yckr_contracts::HttpMethod::Get,
        );
        let failure = Failure::one(diagnostic(
            KyckrCode::from_number(2110),
            "secret-canary",
            None,
            None,
        ));
        let event = InvocationLog::handler_failure_event("handler", &request, &source, &failure);
        let event: serde_json::Value = serde_json::from_str(&event).expect("JSON event");
        assert_eq!(event["route"], "/items/{id}");
        assert_eq!(event["handler"], relative);
        assert_eq!(event["request_id"], "0ABC123DEFG");
        assert_eq!(event["diagnostic_codes"][0], "KY2110");
        assert!(!event.to_string().contains("secret-canary"));
    }

    #[tokio::test]
    async fn invocation_failure_responses_are_correlatable_and_redacted() {
        for kind in ["Handler execution", "Middleware execution"] {
            let request_id = "0ABC123DEFG";
            let failure = Failure::one(diagnostic(
                KyckrCode::from_number(2104),
                "secret-canary",
                None,
                None,
            ));
            let response = ServerResponse::failure_answer(kind, request_id, &failure);
            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
            let header = response
                .headers()
                .get("x-yckr-request-id")
                .and_then(|value| value.to_str().ok());
            assert_eq!(header, Some(request_id));
            let body = to_bytes(response.into_body(), 1024)
                .await
                .expect("redacted body");
            let body = std::str::from_utf8(&body).expect("UTF-8 body");
            assert!(body.contains(kind));
            assert!(body.contains(request_id));
            assert!(!body.contains("secret-canary"));
        }
    }

    #[test]
    fn missing_runtime_events_are_typed_and_never_disclose_runtime_paths() {
        let failure = Failure::one(diagnostic(
            KyckrCode::from_number(2112),
            "Required configured JavaScript runtime was not found.",
            Some(String::from(
                "Correct runtimes.javascript or --javascript-runtime.",
            )),
            None,
        ));
        let event =
            InvocationLog::failure_event("handler", "0ABC123DEFG", Some("javascript"), &failure);
        assert!(event.contains(r#""diagnostic_codes":["KY2112"]"#));
        assert!(event.contains(r#""runtime_family":"javascript""#));
        assert!(event.contains(r#""failure_kind":"not_found""#));
        assert!(!event.contains("runtimes.javascript"));
        assert!(!event.contains("configured JavaScript"));
    }

    fn dynamic_route_project() -> (TempDir, Project) {
        let root = tempfile::tempdir().expect("dynamic project");
        let route = root.path().join("server/controllers/HomeController.js");
        fs::create_dir_all(route.parent().expect("route parent")).expect("route directory");
        fs::write(
            route,
            "@RequestRoute(\"/\")\n@Public\nclass HomeController {\n  @GetRoute\n  getHome() { return {}; }\n}\n",
        )
        .expect("route");
        let project = ProjectDiscovery::discover(root.path()).expect("dynamic discovery");
        (root, project)
    }

    fn static_output_project() -> (TempDir, Project) {
        let root = tempfile::tempdir().expect("static project");
        fs::create_dir_all(root.path().join("client/pages")).expect("pages");
        fs::write(
            root.path().join("client/pages/tac.html"),
            "<main>Static</main>",
        )
        .expect("static source");
        fs::create_dir_all(root.path().join("dist")).expect("dist");
        fs::write(root.path().join("dist/index.html"), "<main>Static</main>")
            .expect("static output");
        let project = ProjectDiscovery::discover(root.path()).expect("static discovery");
        (root, project)
    }

    #[tokio::test]
    async fn handler_readiness_precedes_output_and_binding_but_static_projects_need_no_runtime() {
        let missing_runtime = "/private/credentials/serve-runtime-secret-canary";
        let supervisor = Arc::new(
            HandlerSupervisor::new(HandlerSupervisorOptions {
                runtimes: HandlerRuntimePrograms {
                    javascript: PathBuf::from(missing_runtime),
                    ..HandlerRuntimePrograms::default()
                },
                ..HandlerSupervisorOptions::default()
            })
            .expect("supervisor"),
        );

        let (_dynamic_root, dynamic) = dynamic_route_project();
        let failure = DevServer::bind_backend_with_supervisor(&dynamic, Arc::clone(&supervisor))
            .await
            .expect_err("readiness fails before missing output is inspected");
        let rendered = failure.to_string();
        assert!(rendered.contains("KY2112"), "{rendered}");
        assert!(!rendered.contains("KW1304"), "{rendered}");
        assert!(!rendered.contains(missing_runtime), "{rendered}");

        let (_static_root, static_project) = static_output_project();
        let server = DevServer::bind_backend_with_supervisor(&static_project, supervisor)
            .await
            .expect("static project starts without a handler runtime");
        drop(server);
    }
}
