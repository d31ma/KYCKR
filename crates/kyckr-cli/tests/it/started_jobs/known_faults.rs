use super::StartedJobs;
use crate::backend_support::TestResult;

pub(super) struct KnownFaults;

impl KnownFaults {
    pub(super) const NO_MODEL: [&'static str; 1] = ["dart"];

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
