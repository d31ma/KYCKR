use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;
type FolderBytes = BTreeMap<PathBuf, Vec<u8>>;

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
    const SEEDED_CALLS: &'static str = "{\n  \"seeded\": true\n}\n";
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

    fn new() -> Result<Self, Box<dyn Error>> {
        let project = Self {
            workspace: tempfile::tempdir()?,
        };
        project.write(Self::STATUS_CONTROLLER_PATH, Self::STATUS_CONTROLLER)?;
        project.write(Self::CLIENT_SETUP_PATH, Self::CLIENT_SETUP)?;
        Ok(project)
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

    fn seed_state_folder(&self) -> TestResult {
        self.write(Self::RECORDED_CALLS, Self::SEEDED_CALLS)?;
        self.write(Self::COMPOSED_TYPES, Self::SEEDED_TYPES)
    }

    fn state_folder_bytes(&self) -> Result<FolderBytes, Box<dyn Error>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![self.path().join(".tachyon")];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(&folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                let bytes = std::fs::read(&path)?;
                files.insert(path, bytes);
            }
        }
        Ok(files)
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
fn kyckr_test_leaves_the_state_folder_unchanged_on_a_passing_run() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.seed_state_folder()?;
    let before = project.state_folder_bytes()?;
    let output = project.kyckr_test()?;
    let after = project.state_folder_bytes()?;
    assert!(
        output.status.success(),
        "{}",
        ServerTestProject::text(&output.stderr)
    );
    assert_eq!(before.len(), 2);
    assert_eq!(before, after);
    Ok(())
}

#[test]
fn kyckr_test_leaves_the_state_folder_unchanged_on_a_failing_run() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::FAILING)?;
    project.seed_state_folder()?;
    let before = project.state_folder_bytes()?;
    let output = project.kyckr_test()?;
    let after = project.state_folder_bytes()?;
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        ServerTestProject::text(&output.stderr)
    );
    assert_eq!(before.len(), 2);
    assert_eq!(before, after);
    Ok(())
}

#[test]
fn kyckr_test_leaves_the_state_folder_unchanged_on_a_coverage_run() -> TestResult {
    if !ServerTestProject::node_available() {
        return Ok(());
    }
    let project = ServerTestProject::with_server_unit(ServerTestProject::PASSING)?;
    project.write(ServerTestProject::SERVICE_PATH, ServerTestProject::SERVICE)?;
    project.write(
        ServerTestProject::SETTINGS_PATH,
        ServerTestProject::SETTINGS_WITHOUT_VISIBILITY,
    )?;
    project.seed_state_folder()?;
    let before = project.state_folder_bytes()?;
    let output = project.kyckr_test_with(&["--coverage"])?;
    let after = project.state_folder_bytes()?;
    let stdout = ServerTestProject::text(&output.stdout);
    let stderr = ServerTestProject::text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("coverage: 0 of 2"), "{stdout}");
    assert!(stderr.contains("2022"), "{stderr}");
    assert_eq!(before.len(), 2);
    assert_eq!(before, after);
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
