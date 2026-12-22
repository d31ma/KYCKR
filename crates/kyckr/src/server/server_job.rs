use std::time::Duration;
use yckr_source::project::DeclaredJob;

#[derive(Clone, Copy)]
pub(in crate::server) struct ServerJob {
    restart_after: Option<Duration>,
}

impl ServerJob {
    pub(in crate::server) fn of(job: &DeclaredJob) -> Option<Self> {
        let declared = job.job();
        declared.start_with_server.then(|| Self {
            restart_after: declared.restart_after_seconds.map(Duration::from_secs),
        })
    }

    pub(in crate::server) const fn restart_after(self) -> Option<Duration> {
        self.restart_after
    }
}
