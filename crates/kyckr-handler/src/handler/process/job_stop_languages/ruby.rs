use super::super::job_progress_languages::JobProgressLanguages;
use super::super::{HandlerCancellation, JobOutcome, JobProcess};
use super::JobStopLanguages;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;

struct Ruby;

impl Ruby {
    const STARTED: &'static str = "started";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);
    const AT_ONCE: Duration = Duration::from_secs(3);
    const POLL: Duration = Duration::from_millis(20);
    const RUNS_LONG: &'static str = r#"class Handler
  def self.POST(request)
    File.write(request.body, "")
    sleep 60
  end
end
"#;
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "rb",
        programs: &[("ruby", "--version")],
        tells_its_id: r#"class Handler
  def self.POST(request)
    { "id" => JobProgress.stopped() ? "stopped" : JobProgress.job_id() }
  end
end
"#,
        cleans_up: r##"class Handler
  def self.POST(request)
    progress = ENV.fetch("KYCKR_JOB_PROGRESS")
    File.write("#{progress}.started", "")
    sleep 0.02 until JobProgress.stopped()
    sleep 0.5
    File.write("#{progress}.cleaned", "")
    {}
  end
end
"##,
        fails: r#"class Handler
  def self.POST(request)
    raise "the disk is full"
  end
end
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
    if Ruby::LANGUAGE.available() {
        Ruby::ends_at_once_outside_a_job().await;
    }
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Ruby::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Ruby::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Ruby::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Ruby::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
