#![allow(clippy::expect_used)]

use super::{HandlerSupervisor, HandlerSupervisorOptions, JobOutcome, JobProcess};
use crate::handler::{HandlerCancellation, HandlerSource, YonIsolationPolicy};
use std::fs;
use std::time::Duration;
use yckr_contracts::{HandlerRequest, HandlerResponse, HttpMethod};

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
mod typescript;

pub(super) struct JobProgressLanguages {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    worker: &'static str,
}

impl JobProgressLanguages {
    const PROGRESS_FILE: &'static str = "progress.json";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);

    async fn reports_to_the_named_file(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let root = tempfile::tempdir().expect("project");
        let progress = root.path().join(Self::PROGRESS_FILE);
        let job = Self::job().with_progress_file(progress.clone());
        self.finishes(&root, &job).await;
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&progress).expect("progress file"))
                .expect("progress JSON");
        assert_eq!(
            written,
            serde_json::json!({"done": 9, "total": 9, "unit": "bytes"})
        );
    }

    async fn does_nothing_outside_a_job(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let root = tempfile::tempdir().expect("project");
        self.finishes(&root, &Self::job()).await;
        assert!(!root.path().join(Self::PROGRESS_FILE).exists());
    }

    async fn finishes(&self, root: &tempfile::TempDir, job: &JobProcess) {
        let source = Self::source(root, self.extension, self.worker);
        let outcome = job
            .run(&Self::supervisor(Self::PLACES), &source, &Self::request(""))
            .await;
        assert_eq!(
            Self::finished_body(&outcome)["failed"],
            false,
            "{outcome:?}"
        );
    }

    fn job() -> JobProcess {
        JobProcess::new(Self::LONGEST, HandlerCancellation::default())
    }

    fn available(&self) -> bool {
        self.programs
            .iter()
            .all(|(program, version)| Self::usable(program, version))
    }

    fn say_skipped(&self) {
        eprintln!(
            "skipping {} job progress: missing one of {:?}",
            self.extension, self.programs
        );
    }

    pub(super) fn source(
        root: &tempfile::TempDir,
        extension: &str,
        contents: &str,
    ) -> HandlerSource {
        let relative = format!("server/workers/Mirror.{extension}");
        let path = root.path().join(&relative);
        fs::create_dir_all(path.parent().expect("worker folder")).expect("worker folder");
        fs::write(path, contents).expect("worker source");
        HandlerSource::discover(root.path(), &relative).expect("worker source is valid")
    }

    pub(super) fn supervisor(places: usize) -> HandlerSupervisor {
        HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation: YonIsolationPolicy::Process,
            default_timeout: Duration::from_secs(1),
            max_concurrency: places,
            ..HandlerSupervisorOptions::default()
        })
        .expect("valid supervisor")
    }

    pub(super) fn request(body: &str) -> HandlerRequest {
        let mut request = HandlerRequest::route("job-1", "/mirror", HttpMethod::Post);
        request.body = Some(yckr_contracts::HandlerBody {
            encoding: yckr_contracts::HandlerBodyEncoding::Utf8,
            data: String::from(body),
        });
        request
    }

    pub(super) fn usable(program: &str, version: &str) -> bool {
        std::process::Command::new(program)
            .arg(version)
            .output()
            .is_ok_and(|output| output.status.success())
    }

    pub(super) fn finished_body(outcome: &JobOutcome) -> serde_json::Value {
        let body = Self::finished_response(outcome)
            .body
            .as_ref()
            .unwrap_or_else(|| panic!("the job must answer with a body: {outcome:?}"));
        serde_json::from_str(&body.data).expect("job answer is JSON")
    }

    fn finished_response(outcome: &JobOutcome) -> &HandlerResponse {
        let JobOutcome::Finished(response) = outcome else {
            panic!("the job must finish: {outcome:?}");
        };
        response
    }
}
