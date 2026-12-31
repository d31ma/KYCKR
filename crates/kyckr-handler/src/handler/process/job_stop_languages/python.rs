use super::super::job_progress_languages::JobProgressLanguages;
use super::super::{HandlerCancellation, JobOutcome, JobProcess};
use super::JobStopLanguages;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;

struct Python;

impl Python {
    const STARTED: &'static str = "started";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);
    const AT_ONCE: Duration = Duration::from_secs(3);
    const POLL: Duration = Duration::from_millis(20);
    const RUNS_LONG: &'static str = r#"import time


class Handler:
    @staticmethod
    def POST(request):
        open(request.data.decode(), "w").close()
        time.sleep(60)
"#;
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "py",
        programs: &[("python3", "--version")],
        tells_its_id: r#"class Handler:
    @staticmethod
    def POST(request):
        return {"id": "stopped" if JobProgress.stopped() else JobProgress.job_id()}
"#,
        cleans_up: r#"import os
import time


class Handler:
    @staticmethod
    def POST(request):
        progress = os.environ["KYCKR_JOB_PROGRESS"]
        open(progress + ".started", "w").close()
        while not JobProgress.stopped():
            time.sleep(0.02)
        time.sleep(0.5)
        open(progress + ".cleaned", "w").close()
        return {}
"#,
        fails: r#"class Handler:
    @staticmethod
    def POST(request):
        raise RuntimeError("the disk is full")
"#,
    };

    async fn ends_at_once_outside_a_job() {
        let root = tempfile::tempdir().expect("project");
        let started = root.path().join(Self::STARTED);
        let source = JobProgressLanguages::source(&root, Self::LANGUAGE.extension, Self::RUNS_LONG);
        let supervisor = JobProgressLanguages::supervisor(Self::PLACES);
        let request = JobProgressLanguages::request(&started.to_string_lossy());
        let stop = HandlerCancellation::default();
        let process = JobProcess::new(Self::LONGEST, stop.clone());
        let mut run = Box::pin(process.run(&supervisor, &source, &request));
        let asked = tokio::select! {
            outcome = &mut run => panic!("the run ended before its cancel: {outcome:?}"),
            asked = Self::cancel_after_start(started, &stop) => asked,
        };
        let outcome = run.await;
        assert!(matches!(outcome, JobOutcome::Stopped), "{outcome:?}");
        assert!(asked.elapsed() < Self::AT_ONCE, "{:?}", asked.elapsed());
    }

    async fn cancel_after_start(started: PathBuf, stop: &HandlerCancellation) -> Instant {
        while !started.exists() {
            tokio::time::sleep(Self::POLL).await;
        }
        stop.cancel();
        Instant::now()
    }
}

#[tokio::test]
async fn a_run_outside_a_job_ends_at_once_on_cancel() {
    if Python::LANGUAGE.available() {
        Python::ends_at_once_outside_a_job().await;
    }
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Python::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Python::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Python::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Python::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
