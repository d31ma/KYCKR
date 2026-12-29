use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

struct DatabaseProject {
    workspace: tempfile::TempDir,
}

impl DatabaseProject {
    const WARNING: &'static str = "warning[KY2243]";
    const PASSED: &'static str = "1 passed, 0 failed.";
    const BASE: &'static str = "server/application.json";
    const PROFILE: &'static str = "server/application.test.json";
    const SETUP: &'static str =
        "@TestSetup()\nclass CounterTestSetup {\n  static configure() { return {}; }\n}\n";
    const UNIT: &'static str = "@Test(CounterTestSetup)\nexport default class CounterTest {\n  async testCounts() {\n    Assert.equals(1, 1)\n  }\n}\n";

    fn new() -> Result<Self, Box<dyn Error>> {
        let project = Self {
            workspace: tempfile::tempdir()?,
        };
        project.write("server/tests/CounterTestSetup.js", Self::SETUP)?;
        project.write("server/tests/CounterTest.js", Self::UNIT)?;
        project.use_database(Self::BASE, "shop.db")?;
        Ok(project)
    }

    fn write(&self, relative: &str, contents: &str) -> TestResult {
        let path = self.workspace.path().join(relative);
        std::fs::create_dir_all(path.parent().ok_or("the file has no folder")?)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    fn use_database(&self, settings: &str, name: &str) -> TestResult {
        self.write(name, "")?;
        let location = Self::location(&self.workspace.path().join(name));
        let datasource = serde_json::json!({ "driver": "sqlite", "url": location });
        let application = serde_json::json!({ "datasource": datasource });
        self.write(settings, &application.to_string())
    }

    fn location(path: &Path) -> String {
        let portable = path.display().to_string().replace('\\', "/");
        format!("sqlite:///{}", portable.trim_start_matches('/'))
    }

    fn test(&self) -> std::io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg("test")
            .arg(self.workspace.path())
            .output()
    }

    fn node_available() -> bool {
        Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }
}

#[test]
fn kyckr_test_warns_when_the_units_use_the_database_of_the_server() -> TestResult {
    if !DatabaseProject::node_available() {
        return Ok(());
    }
    let project = DatabaseProject::new()?;
    let output = project.test()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(DatabaseProject::PASSED), "{stdout}{stderr}");
    assert_eq!(
        stderr.matches(DatabaseProject::WARNING).count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains(DatabaseProject::PROFILE), "{stderr}");
    assert!(!stderr.contains("shop.db"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_test_is_quiet_when_the_test_profile_has_its_own_database() -> TestResult {
    if !DatabaseProject::node_available() {
        return Ok(());
    }
    let project = DatabaseProject::new()?;
    project.use_database(DatabaseProject::PROFILE, "tests.db")?;
    let output = project.test()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(DatabaseProject::PASSED), "{stdout}{stderr}");
    assert!(!stderr.contains(DatabaseProject::WARNING), "{stderr}");
    Ok(())
}
