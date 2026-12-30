#![allow(clippy::expect_used)]

use super::job_progress_languages::JobProgressLanguages;
use super::{HandlerCancellation, JobOutcome, JobProcess};
use std::time::Duration;
use yckr_contracts::HandlerResponse;

mod cpp;
mod csharp;
mod dart;
mod fsharp;
mod go;
mod groovy;
mod java;
mod javascript;
mod kotlin;
mod lua;
mod php;
mod python;
mod ruby;
mod rust;
mod stopped_job_run;
mod typescript;

pub(super) use stopped_job_run::StoppedJobRun;

struct JobStopLanguages {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    tells_its_id: &'static str,
    cleans_up: &'static str,
    fails: &'static str,
}

impl JobStopLanguages {
    const PROGRESS_FILE: &'static str = "progress.json";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);
    const JOB_ID: &'static str = "job-1";
    const NO_ID: &'static str = "";
    const ERROR_TEXT: &'static str = "the disk is full";
    const ERROR_FIELD: &'static str = "error";

    async fn a_job_knows_its_id(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let outcome = self.run_in_a_job(self.tells_its_id).await;
        Self::answered_id(&outcome, Self::JOB_ID);
    }

    async fn there_is_no_id_outside_a_job(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let root = tempfile::tempdir().expect("project");
        let outcome = self.run(&root, &Self::job(), self.tells_its_id).await;
        Self::answered_id(&outcome, Self::NO_ID);
    }

    async fn a_stopped_job_cleans_up(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        StoppedJobRun::of(self.extension, self.cleans_up)
            .await
            .cleaned_up_in_time();
    }

    async fn a_failed_job_shows_its_error_text(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let outcome = self.run_in_a_job(self.fails).await;
        let response = Self::finished_response(&outcome);
        let text = Self::error_text(response);
        assert!(response.status >= 400, "{response:?}");
        assert!(text.ends_with(Self::ERROR_TEXT), "{text:?} in {response:?}");
    }

    async fn run_in_a_job(&self, worker: &str) -> JobOutcome {
        let root = tempfile::tempdir().expect("project");
        let job = Self::job().with_progress_file(root.path().join(Self::PROGRESS_FILE));
        self.run(&root, &job, worker).await
    }

    async fn run(&self, root: &tempfile::TempDir, job: &JobProcess, worker: &str) -> JobOutcome {
        let source = JobProgressLanguages::source(root, self.extension, worker);
        job.run(
            &JobProgressLanguages::supervisor(Self::PLACES),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await
    }

    fn job() -> JobProcess {
        JobProcess::new(Self::LONGEST, HandlerCancellation::default())
    }

    fn answered_id(outcome: &JobOutcome, id: &str) {
        assert_eq!(
            JobProgressLanguages::finished_body(outcome)["id"],
            id,
            "{outcome:?}"
        );
    }

    fn finished_response(outcome: &JobOutcome) -> &HandlerResponse {
        let JobOutcome::Finished(response) = outcome else {
            panic!("the job must answer with its error: {outcome:?}");
        };
        response
    }

    fn error_text(response: &HandlerResponse) -> String {
        response
            .error
            .as_ref()
            .map(|error| error.message.clone())
            .or_else(|| Self::error_in_body(response))
            .unwrap_or_default()
    }

    fn error_in_body(response: &HandlerResponse) -> Option<String> {
        let body = response.body.as_ref()?;
        let answer = serde_json::from_str::<serde_json::Value>(&body.data).ok()?;
        answer[Self::ERROR_FIELD].as_str().map(str::to_owned)
    }

    fn available(&self) -> bool {
        self.programs
            .iter()
            .all(|(program, version)| JobProgressLanguages::usable(program, version))
    }

    fn say_skipped(&self) {
        eprintln!(
            "skipping {} job stop: missing one of {:?}",
            self.extension, self.programs
        );
    }
}
