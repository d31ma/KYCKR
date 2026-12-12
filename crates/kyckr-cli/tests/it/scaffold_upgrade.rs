use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::coverage_project::CoverageProject;
use std::error::Error;
use std::path::Path;

struct MigratedScaffold;

impl MigratedScaffold {
    const FIXTURE: &'static str = "tests/fixtures/scaffold-26.36.01-migrated";
    const CONTROLLER: &'static str = "server/controllers/HomeController.js";
    const OLD_ROUTES: &'static str = "server/routes";
    const ENVIRONMENT_EXAMPLE: &'static str = ".env.example";
    const ENVIRONMENT: &'static str = ".env";
    const HOME_PATH: &'static str = "/";
    const SUCCESS: u16 = 200;

    fn project() -> Result<BackendProject, Box<dyn Error>> {
        let project = BackendProject::new()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::FIXTURE);
        CoverageProject::copy_folder(&fixture, &project.root()?)?;
        Ok(project)
    }
}

#[test]
fn a_26_36_01_scaffold_after_migrate_starts_and_answers_from_its_home_controller() -> TestResult {
    let project = MigratedScaffold::project()?;
    let root = project.root()?;
    assert!(root.join(MigratedScaffold::CONTROLLER).is_file());
    assert!(!root.join(MigratedScaffold::OLD_ROUTES).exists());
    std::fs::copy(
        root.join(MigratedScaffold::ENVIRONMENT_EXAMPLE),
        root.join(MigratedScaffold::ENVIRONMENT),
    )?;
    let (backend, address) =
        RunningBackend::ready(project.command(&["--production", "--port", "0"]))?;
    let secret = ControlledBackend::secret(&project)?;
    let (status, body) =
        ControlledBackend::get(&address, MigratedScaffold::HOME_PATH, Some(&secret))?;
    drop(backend);
    assert_eq!(status, MigratedScaffold::SUCCESS, "{body}");
    let answer: serde_json::Value = serde_json::from_str(&body)?;
    assert_eq!(
        answer,
        serde_json::json!({"ok": true, "framework": "Tachyon"})
    );
    Ok(())
}
