use super::StartedJobs;
use crate::backend_support::TestResult;
use crate::served_project::ProbeProject;

pub(super) struct KnownFaults;

impl KnownFaults {
    pub(super) const NO_MODEL: [&'static str; 2] = ["dart", "rs"];
    pub(super) const NO_EMPTY_VALUE: [&'static str; 1] = ["rs"];
    const NOT_COMPILED: &'static str = "error[YC2004]: Handler failed to compile";
    const NO_ANSWER: &'static str = "fn() -> Option<model_0::Copy>";

    pub(super) fn languages_without(faulty: &[&str]) -> Vec<&'static str> {
        let mut languages = StartedJobs::LANGUAGES.to_vec();
        languages.retain(|language| !faulty.contains(language));
        languages
    }
}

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
