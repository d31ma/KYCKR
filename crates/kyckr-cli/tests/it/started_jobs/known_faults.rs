use super::StartedJobs;
use super::csharp::Csharp;
use super::fsharp::Fsharp;
use super::started_job_language::StartedJobLanguage;
use crate::backend_support::TestResult;
use crate::one_test_per_case::one_test_per_case;
use crate::served_project::ProbeProject;
use std::error::Error;

pub(super) struct KnownFaults;

impl KnownFaults {
    pub(super) const NO_MODEL: [&'static str; 2] = ["dart", "rs"];
    pub(super) const NO_EMPTY_VALUE: [&'static str; 1] = ["rs"];
    const REFUSED: [&'static str; 2] = ["cs", "fs"];
    const PLAIN: [StartedJobLanguage; 2] =
        [Csharp::RETURNS_PLAIN_MODEL, Fsharp::RETURNS_PLAIN_MODEL];
    const REFUSED_INPUT: &'static str =
        "The job input does not fit: 'body' contains a field not declared in Copy.";
    const NOT_COMPILED: &'static str = "error[YC2004]: Handler failed to compile";
    const NO_ANSWER: &'static str = "fn() -> Option<model_0::Copy>";

    pub(super) fn languages_without(faulty: &[&str]) -> Vec<&'static str> {
        let mut languages = StartedJobs::LANGUAGES.to_vec();
        languages.retain(|language| !faulty.contains(language));
        languages
    }

    fn jobs(language: &str) -> Result<StartedJobs, Box<dyn Error>> {
        let texts = Self::PLAIN
            .iter()
            .find(|texts| texts.extension == language)
            .ok_or_else(|| format!("no plain model texts for {language}"))?;
        StartedJobs::with_worker_of(texts, texts.copy)
    }
}

fn a_plain_model_is_refused(language: &str) {
    let ran = refused_plain_model(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn refused_plain_model(language: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let jobs = KnownFaults::jobs(language)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let failed = jobs.wait_for("failed", 1)?.remove(0);
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(failed["error"], KnownFaults::REFUSED_INPUT, "{failed}");
    assert_eq!(failed["owner"], StartedJobs::BY_WORKER, "{failed}");
    assert!(jobs.in_state("done")?.is_empty(), "{lines}");
    Ok(())
}

one_test_per_case!(
    known_fault_the_job_refuses_the_plain_model_of_its_worker,
    a_plain_model_is_refused,
    all KnownFaults::REFUSED,
    [in_csharp => "cs", in_fsharp => "fs"]
);

#[test]
fn known_fault_a_dart_worker_that_returns_a_plain_model_fails() -> TestResult {
    if !StartedJobs::usable("dart")? {
        return Ok(());
    }
    let jobs = StartedJobs::with_worker("dart", StartedJobs::language("dart")?.copy)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    jobs.wait_for_worker_runs(3)?;
    let lines = StartedJobs::stopped(backend)?;
    assert!(lines.contains(StartedJobs::WORKER_FAILED), "{lines}");
    assert!(jobs.records()?.is_empty(), "{lines}");
    Ok(())
}

#[test]
fn known_fault_a_rust_worker_that_returns_a_plain_model_does_not_compile() -> TestResult {
    if !StartedJobs::usable("rs")? {
        return Ok(());
    }
    let jobs = StartedJobs::with_worker("rs", StartedJobs::language("rs")?.copy)?;
    let refusal = ProbeProject::refusal(jobs.project.command(&[]))?;
    assert!(refusal.contains(KnownFaults::NOT_COMPILED), "{refusal}");
    assert!(refusal.contains(KnownFaults::NO_ANSWER), "{refusal}");
    Ok(())
}
