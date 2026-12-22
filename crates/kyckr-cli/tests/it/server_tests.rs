use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

struct ServerTestProject {
    workspace: tempfile::TempDir,
}

impl ServerTestProject {
    const SETUP: &'static str =
        "@TestSetup()\nclass CounterTestSetup {\n  static configure() { return {}; }\n}\n";
    const PASSING: &'static str = "@Test(CounterTestSetup)\nexport default class CounterTest {\n  async testCounts() {\n    Assert.equals(1, 1)\n  }\n}\n";
    const FAILING: &'static str = "@Test(CounterTestSetup)\nexport default class CounterTest {\n  async testCounts() {\n    Assert.equals(1, 2)\n  }\n}\n";
    const CLIENT_UNIT: &'static str = "@Test()\nexport default class ViewTest {\n  testShows() {\n    Assert.equals(1, 2)\n  }\n}\n";
    const CLIENT_UNIT_PATH: &'static str = "client/tests/ViewTest.js";
    const COMPOSED_TYPES: &'static str = ".tachyon/types/composed.d.ts";
    const RECORDED_CALLS: &'static str = ".tachyon/coverage/calls.json";
    const CLIENT_RECORD: &'static str = "{\"realms\":{\"client\":{\"ViewStore.show\":\"ViewTest.testShows\"}},\"results\":{\"client\":true},\"successful\":true,\"version\":2}";
    const CLIENT_RECORD_WITHOUT_CALLS: &'static str =
        "{\"realms\":{},\"results\":{\"client\":true},\"successful\":true,\"version\":2}";
    const CLIENT_STORE_PATH: &'static str = "client/services/ViewStore.js";
    const CLIENT_STORE: &'static str = "@Service()\nclass ViewStore {\n  show() { return 1; }\n}\n";
    const CLOCK_STEP_MILLISECONDS: u64 = 1100;
    const SEEDED_TYPES: &'static str = "// seeded before kyckr test\n";
    const SERVICE_PATH: &'static str = "server/services/CounterService.js";
    const SERVICE: &'static str =
        "@Service()\nclass CounterService {\n  count() { return 1; }\n}\n";

    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            workspace: tempfile::tempdir()?,
        })
    }

    fn with_server_unit(unit: &str) -> Result<Self, Box<dyn Error>> {
        let project = Self::new()?;
        project.write("server/tests/CounterTestSetup.js", Self::SETUP)?;
        project.write("server/tests/CounterTest.js", unit)?;
        Ok(project)
    }

    fn write(&self, relative: &str, contents: &str) -> TestResult {
        let path = self.workspace.path().join(relative);
        let folder = path.parent().ok_or("the file has no folder")?;
        std::fs::create_dir_all(folder)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    fn path(&self) -> &Path {
        self.workspace.path()
    }

    fn record(&self) -> Result<serde_json::Value, Box<dyn Error>> {
        let text = std::fs::read_to_string(self.path().join(Self::RECORDED_CALLS))?;
        Ok(serde_json::from_str(&text)?)
    }

    fn kyckr_test_with(&self, arguments: &[&str]) -> std::io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg("test")
            .args(arguments)
            .arg(self.path())
            .output()
    }

    fn kyckr_test(&self) -> std::io::Result<Output> {
        self.kyckr_test_with(&[])
    }

    fn node_available() -> bool {
        Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[test]
fn kyckr_test_runs_a_server_unit_and_writes_no_composed_types() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("  ok  CounterTest.testCounts"), "{stdout}");
    assert!(stdout.contains("1 passed, 0 failed."), "{stdout}");
    assert!(
        !project
            .path()
            .join(ServerTestProject::COMPOSED_TYPES)
            .exists(),
        "kyckr test wrote composed types"
    );
    Ok(())
}

#[test]
fn kyckr_test_reports_a_failed_case_and_exits_with_code_one() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::FAILING)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("FAIL CounterTest.testCounts"), "{stdout}");
    assert!(stdout.contains("0 passed, 1 failed."), "{stdout}");
    assert!(stderr.contains("2020"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_test_does_not_run_client_units() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::CLIENT_UNIT_PATH,
        ServerTestProject::CLIENT_UNIT,
    )?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed, 0 failed."), "{stdout}");
    assert!(!stdout.contains("ViewTest"), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_without_server_units_says_where_to_put_them() -> TestResult {
    let project = ServerTestProject::new()?;
    project.write(
        ServerTestProject::CLIENT_UNIT_PATH,
        ServerTestProject::CLIENT_UNIT,
    )?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert_eq!(
        stdout,
        "No test units found. Place <Name>Test.<ext> under server/tests.\n"
    );
    Ok(())
}

#[test]
fn kyckr_test_help_says_it_writes_no_composed_types() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
        .args(["test", "--help"])
        .output()?;
    let stdout = ServerTestProject::text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("It does not write composed types, a Tac artifact"),
        "{stdout}"
    );
    Ok(())
}

#[test]
fn kyckr_test_failure_hint_names_kyckr_handler_invoke() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::FAILING)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stderr.contains("kyckr handler invoke"), "{stderr}");
    assert!(!stderr.contains("ty handler invoke"), "{stderr}");
    assert!(!stdout.contains("ty handler invoke"), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_writes_only_the_server_realm_into_the_record_on_a_passing_run() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::RECORDED_CALLS,
        ServerTestProject::CLIENT_RECORD,
    )?;
    project.write(
        ServerTestProject::COMPOSED_TYPES,
        ServerTestProject::SEEDED_TYPES,
    )?;
    let output = project.kyckr_test()?;
    assert!(
        output.status.success(),
        "{}",
        ServerTestProject::text(&output.stderr)
    );
    let record = project.record()?;
    assert_eq!(record["results"]["server"], serde_json::Value::Bool(true));
    assert_eq!(record["results"]["client"], serde_json::Value::Bool(true));
    assert_eq!(
        record["realms"]["client"]["ViewStore.show"],
        "ViewTest.testShows"
    );
    assert_eq!(
        std::fs::read_to_string(project.path().join(ServerTestProject::COMPOSED_TYPES))?,
        ServerTestProject::SEEDED_TYPES
    );
    Ok(())
}

#[test]
fn kyckr_test_marks_the_server_realm_failed_on_a_failing_run() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::FAILING)?;
    let output = project.kyckr_test()?;
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        ServerTestProject::text(&output.stderr)
    );
    let record = project.record()?;
    assert_eq!(record["results"]["server"], serde_json::Value::Bool(false));
    Ok(())
}

#[test]
fn kyckr_test_coverage_still_fails_for_an_untested_server_method() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(ServerTestProject::SERVICE_PATH, ServerTestProject::SERVICE)?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("coverage: 0 of 1"), "{stdout}");
    assert!(stderr.contains("2022"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_test_coverage_does_not_fail_for_an_unrecorded_client_method() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::CLIENT_STORE_PATH,
        ServerTestProject::CLIENT_STORE,
    )?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(
        stdout.contains(
            "client coverage: not recorded or out of date. Run yckr --kw test to record it."
        ),
        "{stdout}"
    );
    assert!(!stdout.contains("ViewStore"), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_coverage_shows_a_current_client_record_without_failing() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::CLIENT_STORE_PATH,
        ServerTestProject::CLIENT_STORE,
    )?;
    std::thread::sleep(std::time::Duration::from_millis(
        ServerTestProject::CLOCK_STEP_MILLISECONDS,
    ));
    project.write(
        ServerTestProject::RECORDED_CALLS,
        ServerTestProject::CLIENT_RECORD_WITHOUT_CALLS,
    )?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("coverage: 0 of 1"), "{stdout}");
    assert!(stdout.contains("ViewStore"), "{stdout}");
    assert!(
        !stdout.contains("client coverage: not recorded"),
        "{stdout}"
    );
    Ok(())
}

#[test]
fn kyckr_test_refuses_a_profile_without_its_file() -> TestResult {
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    let output = project.kyckr_test_with(&["--profile", "staging"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(!output.status.success(), "{stdout}\n{stderr}");
    assert!(
        stderr.contains("selected profiles must exist"),
        "{stdout}\n{stderr}"
    );
    Ok(())
}
