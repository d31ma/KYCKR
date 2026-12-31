use super::super::job_progress_languages::JobProgressLanguages;
use super::super::{HandlerCancellation, JobOutcome, JobProcess};
use super::JobStopLanguages;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;

struct Javascript;

impl Javascript {
    const STARTED: &'static str = "started";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);
    const AT_ONCE: Duration = Duration::from_secs(3);
    const POLL: Duration = Duration::from_millis(20);
    const RUNS_LONG: &'static str = r#"import fs from "node:fs"

export class Handler {
  static async POST(request) {
    fs.writeFileSync(await request.text(), "")
    await new Promise((resolve) => setTimeout(resolve, 60000))
    return {}
  }
}
"#;
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "js",
        programs: &[("node", "--version")],
        tells_its_id: r#"export class Handler {
  static POST() {
    return { id: JobProgress.stopped() ? "stopped" : JobProgress.jobId() }
  }
}
"#,
        cleans_up: r#"import fs from "node:fs"

export class Handler {
  static async POST() {
    const progress = process.env.KYCKR_JOB_PROGRESS
    fs.writeFileSync(`${progress}.started`, "")
    while (!JobProgress.stopped()) {
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    fs.writeFileSync(`${progress}.cleaned`, "")
    return {}
  }
}
"#,
        fails: r#"export class Handler {
  static POST() {
    throw new Error("the disk is full")
  }
}
"#,
    };

    async fn ends_at_once_outside_a_job() {
        let root = tempfile::tempdir().expect("project");
        let started = root.path().join(Self::STARTED);
        let source = JobProgressLanguages::source(&root, "js", Self::RUNS_LONG);
        let supervisor = JobProgressLanguages::supervisor(Self::PLACES);
        let request = JobProgressLanguages::request(&started.to_string_lossy());
        let stop = HandlerCancellation::default();
        let run = JobProcess::new(Self::LONGEST, stop.clone());
        let (outcome, asked) = tokio::join!(
            run.run(&supervisor, &source, &request),
            Self::cancel_after_start(started, &stop)
        );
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
    if Javascript::LANGUAGE.available() {
        Javascript::ends_at_once_outside_a_job().await;
    }
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Javascript::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Javascript::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Javascript::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Javascript::LANGUAGE
        .a_failed_job_shows_its_error_text()
        .await;
}
