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
    const CLIENT_UNIT: &'static str = "@Test(ViewTestSetup)\nexport default class ViewTest {\n  testShows() {\n    Assert.equals(1, 2)\n  }\n}\n";
    const CLIENT_UNIT_PATH: &'static str = "client/tests/ViewTest.js";
    const CLIENT_SETUP_PATH: &'static str = "client/tests/ViewTestSetup.js";
    const CLIENT_SETUP: &'static str =
        "@TestSetup()\nclass ViewTestSetup {\n  static configure() { return {}; }\n}\n";
    const STATUS_CONTROLLER_PATH: &'static str = "server/controllers/StatusController.js";
    const STATUS_CONTROLLER: &'static str = "@RequestRoute(\"/api/status\")\n@Public\nclass StatusController {\n  /** @returns {string} */\n  @GetRoute\n  getStatus() { return 'ok'; }\n}\n";
    const COMPOSED_TYPES: &'static str = ".tachyon/types/composed.d.ts";
    const RECORDED_CALLS: &'static str = ".tachyon/coverage/calls.json";
    const CLIENT_RECORD: &'static str = "{\"realms\":{\"client\":{\"ViewStoreService.show\":\"ViewTest.testShows\"}},\"results\":{\"client\":true},\"successful\":true,\"version\":2}";
    const CLIENT_RECORD_WITHOUT_CALLS: &'static str =
        "{\"realms\":{},\"results\":{\"client\":true},\"successful\":true,\"version\":2}";
    const CLIENT_STORE_PATH: &'static str = "client/services/ViewStoreService.js";
    const CLIENT_STORE: &'static str =
        "@Service()\nclass ViewStoreService {\n  show() { return 1; }\n}\n";
    const CLIENT_MANIFEST_PATH: &'static str = "client/manifest.json";
    const CLIENT_MANIFEST_WITHOUT_VISIBILITY: &'static str =
        r#"{"tac":{"visibility":{"check":false}}}"#;
    const CLOCK_STEP_MILLISECONDS: u64 = 1100;
    const SEEDED_TYPES: &'static str = "// seeded before kyckr test\n";
    const SETTINGS_PATH: &'static str = "server/application.json";
    const SETTINGS_WITHOUT_VISIBILITY: &'static str = r#"{"visibility":{"check":false}}"#;
    const SERVICE_PATH: &'static str = "server/services/CounterService.js";
    const SERVICE: &'static str =
        "@Service()\nclass CounterService {\n  count() { return 1; }\n}\n";

    const FIRST_COPY_PATH: &'static str = "server/services/FirstPriceService.js";
    const SECOND_COPY_PATH: &'static str = "server/services/SecondPriceService.js";
    const FIRST_COPY: &'static str = "@Service()\nclass FirstPriceService {\n  total(first, second) {\n    const sum = first.amount + second.amount;\n    const tax = sum * first.rate + second.rate;\n    const fee = tax + first.fee + second.fee;\n    const shipping = fee + first.weight * second.weight;\n    const discount = shipping - first.coupon - second.coupon;\n    const rounded = Math.round(discount * first.scale) / second.scale;\n    const limited = Math.min(rounded, first.limit, second.limit);\n    const floored = Math.max(limited, first.floor, second.floor);\n    const label = String(floored) + first.unit + second.unit;\n    const result = { label, floored, limited, rounded };\n    return result;\n  }\n}\n";
    const SECOND_COPY: &'static str = "@Service()\nclass SecondPriceService {\n  total(first, second) {\n    const sum = first.amount + second.amount;\n    const tax = sum * first.rate + second.rate;\n    const fee = tax + first.fee + second.fee;\n    const shipping = fee + first.weight * second.weight;\n    const discount = shipping - first.coupon - second.coupon;\n    const rounded = Math.round(discount * first.scale) / second.scale;\n    const limited = Math.min(rounded, first.limit, second.limit);\n    const floored = Math.max(limited, first.floor, second.floor);\n    const label = String(floored) + first.unit + second.unit;\n    const result = { label, floored, limited, rounded };\n    return result;\n  }\n}\n";

    fn empty() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            workspace: tempfile::tempdir()?,
        })
    }

    fn with_only_a_test_unit(unit: &str) -> Result<Self, Box<dyn Error>> {
        let project = Self::empty()?;
        project.write_server_unit(unit)?;
        Ok(project)
    }

    fn new() -> Result<Self, Box<dyn Error>> {
        let project = Self::empty()?;
        project.write(Self::STATUS_CONTROLLER_PATH, Self::STATUS_CONTROLLER)?;
        project.write(Self::CLIENT_SETUP_PATH, Self::CLIENT_SETUP)?;
        Ok(project)
    }

    fn with_server_unit(unit: &str) -> Result<Self, Box<dyn Error>> {
        let project = Self::new()?;
        project.write_server_unit(unit)?;
        Ok(project)
    }

    fn write_server_unit(&self, unit: &str) -> TestResult {
        self.write("server/tests/CounterTestSetup.js", Self::SETUP)?;
        self.write("server/tests/CounterTest.js", unit)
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
fn kyckr_test_help_describes_only_the_server_tests() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
        .args(["test", "--help"])
        .output()?;
    let stdout = ServerTestProject::text(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("Run the server `Test` units under server/tests"),
        "{stdout}"
    );
    for client_word in ["composed types", "page artifact", "client"] {
        assert!(!stdout.contains(client_word), "{client_word}: {stdout}");
    }
    Ok(())
}

#[test]
fn kyckr_test_runs_the_units_of_a_project_without_a_controller() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_only_a_test_unit(ServerTestProject::PASSING)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed, 0 failed."), "{stdout}");
    assert!(!stderr.contains("YC1002"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_test_fails_for_a_failed_case_of_a_project_without_a_controller() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_only_a_test_unit(ServerTestProject::FAILING)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("0 passed, 1 failed."), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_still_checks_the_rules_of_a_project_without_a_controller() -> TestResult {
    let project = ServerTestProject::with_only_a_test_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::FIRST_COPY_PATH,
        ServerTestProject::FIRST_COPY,
    )?;
    project.write(
        ServerTestProject::SECOND_COPY_PATH,
        ServerTestProject::SECOND_COPY,
    )?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stderr.contains("1315"), "{stderr}");
    assert!(!stdout.contains("passed"), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_in_an_empty_project_names_only_server_files() -> TestResult {
    let project = ServerTestProject::empty()?;
    let output = project.kyckr_test()?;
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("YC1002"), "{stderr}");
    assert!(stderr.contains("server/tests"), "{stderr}");
    assert!(stderr.contains("server/controllers"), "{stderr}");
    assert!(!stderr.contains("client"), "{stderr}");
    assert!(!stderr.contains("view"), "{stderr}");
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
        record["realms"]["client"]["ViewStoreService.show"],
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
    project.write(
        ServerTestProject::SETTINGS_PATH,
        ServerTestProject::SETTINGS_WITHOUT_VISIBILITY,
    )?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("coverage: 0 of 2"), "{stdout}");
    assert!(stderr.contains("2022"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_test_coverage_leaves_an_unrecorded_client_method_out() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::CLIENT_STORE_PATH,
        ServerTestProject::CLIENT_STORE,
    )?;
    project.write(
        ServerTestProject::CLIENT_MANIFEST_PATH,
        ServerTestProject::CLIENT_MANIFEST_WITHOUT_VISIBILITY,
    )?;
    project.write(
        ServerTestProject::SETTINGS_PATH,
        ServerTestProject::SETTINGS_WITHOUT_VISIBILITY,
    )?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let stdout = ServerTestProject::text(&output.stdout);
    assert!(stdout.contains("coverage: 0 of 1"), "{stdout}");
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
fn kyckr_test_shows_a_current_client_record() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::CLIENT_STORE_PATH,
        ServerTestProject::CLIENT_STORE,
    )?;
    project.write(
        ServerTestProject::CLIENT_MANIFEST_PATH,
        ServerTestProject::CLIENT_MANIFEST_WITHOUT_VISIBILITY,
    )?;
    project.write(
        ServerTestProject::SETTINGS_PATH,
        ServerTestProject::SETTINGS_WITHOUT_VISIBILITY,
    )?;
    std::thread::sleep(std::time::Duration::from_millis(
        ServerTestProject::CLOCK_STEP_MILLISECONDS,
    ));
    project.write(
        ServerTestProject::RECORDED_CALLS,
        ServerTestProject::CLIENT_RECORD_WITHOUT_CALLS,
    )?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("coverage: 0 of 2"), "{stdout}");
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

#[test]
fn kyckr_test_refuses_duplicated_code_like_kyckr_serve() -> TestResult {
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(
        ServerTestProject::FIRST_COPY_PATH,
        ServerTestProject::FIRST_COPY,
    )?;
    project.write(
        ServerTestProject::SECOND_COPY_PATH,
        ServerTestProject::SECOND_COPY,
    )?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(!output.status.success(), "{stdout}\n{stderr}");
    assert!(stderr.contains("1315"), "{stderr}");
    assert!(!stdout.contains("CounterTest.testCounts"), "{stdout}");
    Ok(())
}

#[test]
fn kyckr_test_refuses_an_unused_public_method_without_the_visibility_switch() -> TestResult {
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(ServerTestProject::SERVICE_PATH, ServerTestProject::SERVICE)?;
    let output = project.kyckr_test()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert!(!output.status.success(), "{stdout}\n{stderr}");
    assert!(stderr.contains("1333"), "{stderr}");
    assert!(!stdout.contains("CounterTest.testCounts"), "{stdout}");
    Ok(())
}
