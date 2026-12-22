use super::server_job::ServerJob;
use kyckr_jobs::settings::JobRestartSettings;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

pub(in crate::server) struct ServerJobs {
    jobs: HashMap<String, ServerJob>,
    settings: JobRestartSettings,
    restarts: Mutex<HashMap<String, u64>>,
}

impl ServerJobs {
    const LONG_RUN: Duration = Duration::from_mins(10);

    pub(in crate::server) fn new(
        jobs: HashMap<String, ServerJob>,
        settings: JobRestartSettings,
    ) -> Self {
        Self {
            jobs,
            settings,
            restarts: Mutex::new(HashMap::new()),
        }
    }

    pub(in crate::server) fn names(&self) -> impl Iterator<Item = &String> {
        self.jobs.keys()
    }

    pub(in crate::server) fn wait_after_failure(
        &self,
        job: &str,
        ran: Duration,
    ) -> Option<Duration> {
        let wait = self.next_wait(job, ran);
        Self::log_last_failure(job, wait);
        wait
    }

    fn next_wait(&self, job: &str, ran: Duration) -> Option<Duration> {
        let wait = self.jobs.get(job)?.restart_after?;
        self.count_restart(job, ran).then_some(wait)
    }

    fn log_last_failure(job: &str, wait: Option<Duration>) {
        if wait.is_none() {
            eprintln!("Job '{job}' failed and is not started again by this server.");
        }
    }

    fn count_restart(&self, job: &str, ran: Duration) -> bool {
        let before = self.restarts_before(job, ran);
        let allowed = before < self.settings.most;
        self.save_restarts(job, before + u64::from(allowed));
        allowed
    }

    fn restarts_before(&self, job: &str, ran: Duration) -> u64 {
        if ran >= Self::LONG_RUN {
            return 0;
        }
        self.saved_restarts(job)
    }

    fn saved_restarts(&self, job: &str) -> u64 {
        let restarts = self.restarts.lock().unwrap_or_else(PoisonError::into_inner);
        restarts.get(job).copied().unwrap_or_default()
    }

    fn save_restarts(&self, job: &str, count: u64) {
        let mut restarts = self.restarts.lock().unwrap_or_else(PoisonError::into_inner);
        restarts.insert(job.to_owned(), count);
    }
}

#[cfg(test)]
mod tests {
    use super::{ServerJob, ServerJobs};
    use kyckr_jobs::settings::JobRestartSettings;
    use std::collections::HashMap;
    use std::time::Duration;

    const JOB: &str = "mirror";
    const WAIT: Duration = Duration::from_secs(7);
    const SHORT: Duration = Duration::from_secs(1);

    fn jobs(restart_after: Option<Duration>, most: u64) -> ServerJobs {
        let job = ServerJob { restart_after };
        ServerJobs::new(
            HashMap::from([(JOB.to_owned(), job)]),
            JobRestartSettings { most },
        )
    }

    #[test]
    fn a_failed_run_waits_and_restarts_up_to_the_limit() {
        let jobs = jobs(Some(WAIT), 2);
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), Some(WAIT));
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), Some(WAIT));
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), None);
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), None);
    }

    #[test]
    fn a_long_run_starts_the_count_again() {
        let jobs = jobs(Some(WAIT), 1);
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), Some(WAIT));
        assert_eq!(
            jobs.wait_after_failure(JOB, ServerJobs::LONG_RUN),
            Some(WAIT)
        );
        assert_eq!(jobs.wait_after_failure(JOB, SHORT), None);
    }

    #[test]
    fn a_job_without_a_wait_and_an_unknown_job_never_restart() {
        assert_eq!(jobs(None, 5).wait_after_failure(JOB, SHORT), None);
        assert_eq!(jobs(Some(WAIT), 5).wait_after_failure("other", SHORT), None);
    }
}
