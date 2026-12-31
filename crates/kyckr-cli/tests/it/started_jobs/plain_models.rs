use super::StartedJobs;
use super::csharp::Csharp;
use super::fsharp::Fsharp;
use super::started_job_language::StartedJobLanguage;
use crate::backend_support::TestResult;
use crate::one_test_per_case::one_test_per_case;
use serde_json::Value;
use std::error::Error;

struct PlainModels;

impl PlainModels {
    const LANGUAGES: [&'static str; 2] = ["cs", "fs"];
    const TEXTS: [StartedJobLanguage; 2] =
        [Csharp::RETURNS_PLAIN_MODEL, Fsharp::RETURNS_PLAIN_MODEL];

    fn jobs(language: &str) -> Result<StartedJobs, Box<dyn Error>> {
        let texts = Self::TEXTS
            .iter()
            .find(|texts| texts.extension == language)
            .ok_or_else(|| format!("no plain model texts for {language}"))?;
        StartedJobs::with_worker_of(texts, texts.copy)
    }
}

fn a_plain_model_starts_its_job(language: &str) {
    let ran = started_with_a_plain_model(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_with_a_plain_model(language: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let jobs = PlainModels::jobs(language)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let done = jobs.wait_for("done", 1)?.remove(0);
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(done["owner"], StartedJobs::BY_WORKER, "{done}");
    assert_eq!(done["title"], "night copy", "{done}");
    assert_eq!(jobs.in_state("failed")?, Vec::<Value>::new(), "{lines}");
    Ok(())
}

one_test_per_case!(
    a_worker_that_returns_a_plain_model_starts_its_job,
    a_plain_model_starts_its_job,
    all PlainModels::LANGUAGES,
    [in_csharp => "cs", in_fsharp => "fs"]
);
