use crate::backend_checks::BackendChecks;
use kyckr::{Failure, PreparedProject, Project};
use std::path::Path;

pub struct ProjectRulePass;

impl ProjectRulePass {
    pub fn check(root: &Path) -> Result<Project, Failure> {
        Ok(PreparedProject::discover(root, &BackendChecks)?.into_project())
    }
}
