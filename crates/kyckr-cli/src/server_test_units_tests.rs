#![allow(clippy::expect_used)]

use super::ServerTestUnits;
use std::path::PathBuf;

struct UnitProject {
    folder: tempfile::TempDir,
}

impl UnitProject {
    const CONTROLLER: (&'static str, &'static str) = (
        "server/controllers/StatusController.js",
        "@RequestRoute(\"/api/status\")\n@Public\nclass StatusController {\n  /** @returns {string} */\n  @GetRoute\n  getStatus() { return 'ok'; }\n}\n",
    );
    const SETUP: (&'static str, &'static str) = (
        "server/tests/UnitTestSetup.js",
        "@TestSetup()\nclass UnitTestSetup {\n  static configure() { return {}; }\n}\n",
    );
    const UNIT: (&'static str, &'static str) = (
        "server/tests/OneTest.js",
        "@Test(UnitTestSetup)\nexport default class OneTest {\n  async testPasses() {\n    Assert.equals(1, 1)\n  }\n}\n",
    );

    fn with(files: &[(&str, &str)]) -> Self {
        let folder = tempfile::tempdir().expect("project");
        for (relative, contents) in files {
            let path = folder.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, contents).expect("project file");
        }
        Self { folder }
    }

    fn units(&self) -> ServerTestUnits<'_> {
        ServerTestUnits::check(self.folder.path()).expect("checked units")
    }
}

#[test]
fn the_units_run_from_the_copy_that_the_rule_check_made() {
    let project = UnitProject::with(&[
        UnitProject::CONTROLLER,
        UnitProject::SETUP,
        UnitProject::UNIT,
    ]);
    let units = project.units();
    let checked = units.checked.as_ref().expect("checked project");
    let sources = units.sources().expect("sources");
    assert_eq!(sources[0].execution_root(), checked.snapshot_root());
}

#[test]
fn a_project_without_a_controller_still_runs_its_units() {
    let project = UnitProject::with(&[UnitProject::SETUP, UnitProject::UNIT]);
    let units = project.units();
    assert!(units.checked.is_none());
    assert_eq!(units.paths(), [PathBuf::from(UnitProject::UNIT.0)]);
    assert_eq!(units.sources().expect("sources").len(), 1);
}
