use crate::handler::HandlerCancellation;
use crate::handler::process::job_progress_languages::JobProgressLanguages;
use crate::handler::process::{JobOutcome, JobProcess};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::Instant;

pub(in crate::handler::process) struct StoppedJobRun {
    root: tempfile::TempDir,
    outcome: JobOutcome,
    waited: Duration,
}

impl StoppedJobRun {
    const PROGRESS_FILE: &'static str = "progress.json";
    const STARTED: &'static str = ".started";
    const CLEANED: &'static str = ".cleaned";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);
    const GRACE: Duration = Duration::from_secs(5);
    const POLL: Duration = Duration::from_millis(20);

    pub(in crate::handler::process) async fn of(extension: &str, worker: &str) -> Self {
        let root = tempfile::tempdir().expect("project");
        let stop = HandlerCancellation::default();
        let job = JobProcess::new(Self::LONGEST, stop.clone())
            .with_progress_file(Self::beside(root.path(), ""));
        let source = JobProgressLanguages::source(&root, extension, worker);
        let supervisor = JobProgressLanguages::supervisor(Self::PLACES);
        let request = JobProgressLanguages::request("");
        let mut run = Box::pin(job.run(&supervisor, &source, &request));
        let asked = tokio::select! {
            outcome = &mut run => panic!("the job ended before its stop: {outcome:?}"),
            asked = Self::stop_after_start(&root, &stop) => asked,
        };
        let outcome = run.await;
        Self {
            root,
            outcome,
            waited: asked.elapsed(),
        }
    }

    pub(in crate::handler::process) fn cleaned_up_in_time(&self) {
        assert!(
            matches!(self.outcome, JobOutcome::Stopped),
            "{:?}",
            self.outcome
        );
        assert!(
            self.file(Self::CLEANED).exists(),
            "the job did not clean up"
        );
        assert!(self.waited < Self::GRACE, "{:?}", self.waited);
    }

    pub(in crate::handler::process) fn file(&self, ending: &str) -> PathBuf {
        Self::beside(self.root.path(), ending)
    }

    async fn stop_after_start(root: &tempfile::TempDir, stop: &HandlerCancellation) -> Instant {
        let started = Self::beside(root.path(), Self::STARTED);
        while !started.exists() {
            tokio::time::sleep(Self::POLL).await;
        }
        stop.cancel();
        Instant::now()
    }

    fn beside(root: &Path, ending: &str) -> PathBuf {
        root.join(format!("{}{ending}", Self::PROGRESS_FILE))
    }
}
