#![allow(clippy::expect_used)]

use super::HandlerSource;
use crate::Project;
use crate::project::ProjectDiscovery;
use std::path::PathBuf;

struct TestUnitProject {
    folder: tempfile::TempDir,
}

impl TestUnitProject {
    const UNITS: [&'static str; 2] = ["server/tests/OneTest.js", "server/tests/TwoTest.js"];
    const MISSING_UNIT: &'static str = "server/tests/MissingTest.js";
    const CONTROLLER_PATH: &'static str = "server/controllers/StatusController.js";
    const CONTROLLER: &'static str = "@RequestRoute(\"/api/status\")\n@Public\nclass StatusController {\n  /** @returns {string} */\n  @GetRoute\n  getStatus() { return 'ok'; }\n}\n";
    const SETUP_PATH: &'static str = "server/tests/UnitTestSetup.js";
    const SETUP: &'static str =
        "@TestSetup()\nclass UnitTestSetup {\n  static configure() { return {}; }\n}\n";

    fn new() -> Self {
        let project = Self {
            folder: tempfile::tempdir().expect("project"),
        };
        std::fs::create_dir_all(project.folder.path().join("server/tests")).expect("tests folder");
        project.write(Self::SETUP_PATH, Self::SETUP);
        project.write(Self::UNITS[0], &Self::unit("OneTest"));
        project.write(Self::UNITS[1], &Self::unit("TwoTest"));
        project
    }

    fn write(&self, relative: &str, contents: &str) {
        std::fs::write(self.folder.path().join(relative), contents).expect("project file");
    }

    fn unit(name: &str) -> String {
        format!(
            "@Test(UnitTestSetup)\nexport default class {name} {{\n  async testPasses() {{\n    Assert.equals(1, 1)\n  }}\n}}\n"
        )
    }

    fn checked(&self) -> Project {
        std::fs::create_dir_all(self.folder.path().join("server/controllers"))
            .expect("controllers folder");
        self.write(Self::CONTROLLER_PATH, Self::CONTROLLER);
        ProjectDiscovery::discover(self.folder.path()).expect("checked project")
    }

    fn discover(&self, units: &[&str]) -> Result<Vec<HandlerSource>, crate::Failure> {
        let units: Vec<PathBuf> = units.iter().map(PathBuf::from).collect();
        HandlerSource::discover_test_units(self.folder.path(), &units)
    }
}

#[test]
fn the_test_units_of_one_run_share_one_copy_of_the_server_files() {
    let sources = TestUnitProject::new()
        .discover(&TestUnitProject::UNITS)
        .expect("test units");
    let paths: Vec<&str> = sources.iter().map(HandlerSource::relative_path).collect();
    assert_eq!(paths, TestUnitProject::UNITS);
    assert_eq!(sources[0].execution_root(), sources[1].execution_root());
    assert_ne!(sources[0].execution_path(), sources[1].execution_path());
}

#[test]
fn each_test_unit_runs_the_same_code_as_when_it_is_discovered_alone() {
    let project = TestUnitProject::new();
    let together = project
        .discover(&TestUnitProject::UNITS)
        .expect("test units");
    for source in together {
        let alone = HandlerSource::discover(project.folder.path(), source.relative_path())
            .expect("one test unit");
        assert_eq!(
            std::fs::read(source.execution_path()).expect("shared code"),
            std::fs::read(alone.execution_path()).expect("own code")
        );
    }
}

#[test]
fn a_missing_test_unit_is_named_in_the_failure() {
    let failure = TestUnitProject::new()
        .discover(&[TestUnitProject::UNITS[0], TestUnitProject::MISSING_UNIT])
        .expect_err("missing unit");
    let message = &failure.diagnostics()[0].message;
    assert!(message.contains(TestUnitProject::MISSING_UNIT), "{message}");
}

#[test]
fn a_run_without_test_units_makes_no_copy() {
    let sources = TestUnitProject::new().discover(&[]).expect("no test units");
    assert!(sources.is_empty());
}

#[test]
fn the_test_units_run_from_the_copy_of_the_checked_project() {
    let project = TestUnitProject::new();
    let checked = project.checked();
    let units = TestUnitProject::UNITS.map(PathBuf::from);
    let sources = HandlerSource::discover_checked_test_units(&checked, &units).expect("test units");
    for source in &sources {
        let alone = HandlerSource::discover(project.folder.path(), source.relative_path())
            .expect("one test unit");
        assert_eq!(source.execution_root(), checked.snapshot_root());
        assert_eq!(
            std::fs::read(source.execution_path()).expect("shared code"),
            std::fs::read(alone.execution_path()).expect("own code")
        );
    }
}

#[test]
fn a_missing_test_unit_of_a_checked_project_is_named_in_the_failure() {
    let checked = TestUnitProject::new().checked();
    let units = [PathBuf::from(TestUnitProject::MISSING_UNIT)];
    let failure =
        HandlerSource::discover_checked_test_units(&checked, &units).expect_err("missing unit");
    let message = &failure.diagnostics()[0].message;
    assert!(message.contains(TestUnitProject::MISSING_UNIT), "{message}");
}
