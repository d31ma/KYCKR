use crate::project_rule_pass::ProjectRulePass;
use kyckr::{Failure, Project};
use std::path::{Path, PathBuf};
use yckr_cli::CliFailure;

pub struct ServerTestRules;

impl ServerTestRules {
    const NO_SOURCE: u16 = 1002;
    const NO_SOURCE_MESSAGE: &'static str = "No controller or test unit was found.";
    const NO_SOURCE_HINT: &'static str =
        "Add a controller in server/controllers/, or <Name>Test.<ext> under server/tests/.";

    pub fn check(project: &Path, units: &[PathBuf]) -> Result<Option<Project>, Failure> {
        ProjectRulePass::check(project)
            .map(Some)
            .or_else(|failure| Self::without_a_controller(failure, units).map(|()| None))
    }

    fn without_a_controller(failure: Failure, units: &[PathBuf]) -> Result<(), Failure> {
        if !Self::is_no_source(&failure) {
            return Err(failure);
        }
        Self::require_units(units)
    }

    fn is_no_source(failure: &Failure) -> bool {
        failure
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.code == Failure::yckr_code(Self::NO_SOURCE))
    }

    fn require_units(units: &[PathBuf]) -> Result<(), Failure> {
        if units.is_empty() {
            return Err(CliFailure::create(
                Self::NO_SOURCE,
                Self::NO_SOURCE_MESSAGE,
                Self::NO_SOURCE_HINT,
            ));
        }
        Ok(())
    }
}
