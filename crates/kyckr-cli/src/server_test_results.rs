use crate::other_realm::OtherRealm;
use crate::realm_coverage::RealmCoverage;
use kyckr::Failure;
use std::path::Path;
use yckr_cli::CliFailure;
use yckr_cli::test_output::TestOutput;
use yckr_source::method_coverage::RecordedCalls;

pub struct ServerTestResults {
    passed: usize,
    failed: usize,
    calls: RecordedCalls,
    output: TestOutput,
}

impl ServerTestResults {
    const OWN_REALM: &'static str = "server";
    const OTHER_REALM: &'static str = "client";
    const OTHER_COMMAND: &'static str = "yckr --kw";
    const FAILED_CASES: u16 = 2020;
    const FAILED_MESSAGE: &'static str = "One or more test cases failed.";
    const FAILED_HINT: &'static str =
        "Fix the reported cases, or run one unit with kyckr handler invoke for its full output.";

    #[must_use]
    pub fn new(output: TestOutput) -> Self {
        Self {
            passed: 0,
            failed: 0,
            calls: RecordedCalls::default(),
            output,
        }
    }

    pub fn add_unit(&mut self, realm: &str, language: &str, answered: bool) {
        self.calls.add_unit(realm, language, answered);
    }

    pub fn unit_failed(&mut self, portable: &str, message: &str) {
        self.failed += 1;
        self.output.failure(&format!("FAIL {portable}: {message}"));
    }

    pub fn add_calls(&mut self, realm: &str, case: &str, called: &[String]) {
        self.calls.add(realm, case, called);
    }

    pub fn record(&mut self, unit: &str, name: &str, passed: bool, error: Option<&str>) {
        let reason = error.unwrap_or("failed");
        self.count(passed, &format!("{unit}.{name}"), reason);
    }

    pub fn finish(&self, project: &Path, coverage: bool) -> Result<(), Failure> {
        let other = OtherRealm::capture(project, Self::OTHER_REALM, Self::OTHER_COMMAND);
        println!("{} passed, {} failed.", self.passed, self.failed);
        self.write_own_realm(project)?;
        self.refuse_failed_cases()?;
        RealmCoverage::check(project, Self::OWN_REALM, &self.calls, &other, coverage)
    }

    fn count(&mut self, passed: bool, case: &str, reason: &str) {
        if passed {
            self.passed += 1;
            self.output.line(&format!("  ok  {case}"));
            return;
        }
        self.failed += 1;
        self.output.failure(&format!("FAIL {case}: {reason}"));
    }

    fn write_own_realm(&self, project: &Path) -> Result<(), Failure> {
        let mut calls = self.calls.clone();
        calls.set_realm_successful(Self::OWN_REALM, self.failed == 0);
        calls.write_realm(project, Self::OWN_REALM)
    }

    fn refuse_failed_cases(&self) -> Result<(), Failure> {
        if self.failed == 0 {
            return Ok(());
        }
        Err(CliFailure::create(
            Self::FAILED_CASES,
            Self::FAILED_MESSAGE,
            Self::FAILED_HINT,
        ))
    }
}
