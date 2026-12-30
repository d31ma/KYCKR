use crate::server_test_rules::ServerTestRules;
use kyckr::method_coverage::test_units;
use kyckr::{Failure, HandlerSource, Project};
use std::path::{Path, PathBuf};

pub struct ServerTestUnits<'a> {
    project: &'a Path,
    paths: Vec<PathBuf>,
    checked: Option<Project>,
}

impl<'a> ServerTestUnits<'a> {
    pub const REALM: &'static str = "server";

    pub fn check(project: &'a Path) -> Result<Self, Failure> {
        let paths = test_units::units(project, Self::REALM);
        let checked = ServerTestRules::check(project, &paths)?;
        Ok(Self {
            project,
            paths,
            checked,
        })
    }

    #[must_use]
    pub const fn project(&self) -> &Path {
        self.project
    }

    #[must_use]
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn sources(&self) -> Result<Vec<HandlerSource>, Failure> {
        self.checked.as_ref().map_or_else(
            || HandlerSource::discover_test_units(self.project, &self.paths),
            |checked| HandlerSource::discover_checked_test_units(checked, &self.paths),
        )
    }
}

#[cfg(test)]
#[path = "server_test_units_tests.rs"]
mod server_test_units_tests;
