use super::super::{HandlerCancellation, HandlerSource};
use super::job_stop_file::JobStopFile;
use super::{HandlerSupervisor, JobOutcome};
use crate::Failure;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;
use yckr_contracts::{HandlerRequest, HandlerResponse};

#[derive(Clone, Debug)]
pub struct JobProcess {
    longest: Duration,
    stop: HandlerCancellation,
    progress: Option<PathBuf>,
}

impl JobProcess {
    const STOP_GRACE: Duration = Duration::from_secs(5);

    #[must_use]
    pub const fn new(longest: Duration, stop: HandlerCancellation) -> Self {
        Self {
            longest,
            stop,
            progress: None,
        }
    }

    #[must_use]
    pub fn with_progress_file(mut self, path: PathBuf) -> Self {
        self.progress = Some(path);
        self
    }

    pub async fn run(
        &self,
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> JobOutcome {
        let job_supervisor = self.job_supervisor(supervisor);
        let deadline = Instant::now() + self.longest;
        let run = self.run_checked(&job_supervisor, source, request, deadline);
        let result = JobStopFile::beside(self.progress.as_deref())
            .tells_during(run, &self.stop)
            .await;
        JobOutcome::of(result, self.stop.is_cancelled(), Instant::now() >= deadline)
    }

    fn job_supervisor(&self, supervisor: &HandlerSupervisor) -> HandlerSupervisor {
        let mut job_supervisor = supervisor.clone();
        job_supervisor.job_progress.clone_from(&self.progress);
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
