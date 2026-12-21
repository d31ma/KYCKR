use super::super::{HandlerCancellation, HandlerSource};
use super::{HandlerSupervisor, JobOutcome};
use crate::Failure;
use std::time::Duration;
use tokio::time::Instant;
use yckr_contracts::{HandlerRequest, HandlerResponse};

#[derive(Clone, Debug)]
pub struct JobProcess {
    longest: Duration,
    stop: HandlerCancellation,
}

impl JobProcess {
    const STOP_GRACE: Duration = Duration::from_secs(5);

    #[must_use]
    pub const fn new(longest: Duration, stop: HandlerCancellation) -> Self {
        Self { longest, stop }
    }

    pub async fn run(
        &self,
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> JobOutcome {
        let job_supervisor = Self::job_supervisor(supervisor);
        let deadline = Instant::now() + self.longest;
        let result = self
            .run_checked(&job_supervisor, source, request, deadline)
            .await;
        JobOutcome::of(result, self.stop.is_cancelled(), Instant::now() >= deadline)
    }

    fn job_supervisor(supervisor: &HandlerSupervisor) -> HandlerSupervisor {
        let mut job_supervisor = supervisor.clone();
        job_supervisor.options.cancellation_grace = Self::STOP_GRACE;
        job_supervisor.runs_job = true;
        job_supervisor
    }

    async fn run_checked(
        &self,
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        request: &HandlerRequest,
        deadline: Instant,
    ) -> Result<HandlerResponse, Failure> {
        supervisor
            .options
            .isolation
            .validate_backend_language(source.language())?;
        let direct_protocol = supervisor.uses_direct_protocol(source);
        supervisor
            .run_process(source, request, direct_protocol, deadline, &self.stop)
            .await
    }
}
