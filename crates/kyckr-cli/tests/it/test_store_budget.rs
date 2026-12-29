use crate::fake_programs::FakePrograms;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

struct StoreBudgetProject {
    workspace: tempfile::TempDir,
}

impl StoreBudgetProject {
    const GO_SERVICE: &'static str = "// @Service
type EventsService struct{}

func (service *EventsService) Write(number int) error {
	_, err := DataSource{}.Insert(\"hd-events\", map[string]any{\"n\": number})
	return err
}
";

    const GO_CONTROLLER: &'static str = "// @RequestRoute(\"/events\")
// @Public
type EventsController struct {
	// @Needs
	events *EventsService
}

// @GetRoute
func (controller *EventsController) GetEvent() error {
	return controller.events.Write(1)
}
";

    const GO_SETUP: &'static str = "// @TestSetup
type EventsTestSetup struct{}

func (EventsTestSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {
	return NewBehaviorConfiguration(), nil
}
";

    const GO_UNIT: &'static str = "// @Test(EventsTestSetup, {\"partition\":\"tests\"})
type EventsServiceTest struct {
	behaviors *BehaviorContext
}

func (test *EventsServiceTest) saves(number int) bool {
	created := (DataSource{}).CreateCollection(\"hd-events\")
	return created == nil && (&EventsService{}).Write(number) == nil
}

func (test *EventsServiceTest) warmUp() {
	test.saves(0)
}

func (test *EventsServiceTest) TestTheFirstWrite() {
	test.warmUp()
	Assert.IsTrue(test.saves(1), \"the write is saved\")
}

func (test *EventsServiceTest) TestTheSecondWrite() {
	Assert.IsTrue(test.saves(2), \"the write is saved\")
}

func (test *EventsServiceTest) TestTheThirdWrite() {
	Assert.IsTrue(test.saves(3), \"the write is saved\")
}

func (test *EventsServiceTest) TestTheFourthWrite() {
	Assert.IsTrue(test.saves(4), \"the write is saved\")
}
";
    const ENGINE: &'static str = "byckr";
    const SLOW_ENGINE: &'static str = r#"#!/bin/sh
case "$1" in version) exit 0;; esac
while read -r request; do
  case "$request" in
    *'"op":"handshake"'*) result='{"protocolVersion":1}';;
    *'"op":"putData"'*) sleep 1.5; result='"saved"';;
    *) result='{}';;
  esac
  printf '{"ok":true,"result":%s}\n' "$result"
done
"#;
    const ENGINE_ROOT: &'static str = "engine-root";
    const PROJECT: &'static str = "project";
    const GO: &'static str = "go";
    const GO_VERSION: &'static str = "version";
    const STORE_TIMEOUT_MS: u64 = 5000;
    const UNIT_DEADLINE_SECONDS: u64 = 300;
    const PROFILE: &'static str = "YON_PROFILE";
    const PASSED_CASE: &'static str = "ok  EventsServiceTest.";
    const CASES: usize = 4;
    const WARM_UP_WRITES: usize = 1;
    const WRITE: &'static str = "document.insert";

    fn new() -> Result<Self, Box<dyn Error>> {
        let workspace = tempfile::tempdir()?;
        std::fs::create_dir_all(workspace.path().join(Self::ENGINE_ROOT))?;
        let project = Self { workspace };
        let datasource = serde_json::json!({
            "driver": "byckr",
            "url": project.root_url()?,
            "timeout": Self::STORE_TIMEOUT_MS,
            "logcalls": true,
        });
        let application = serde_json::json!({
            "datasource": datasource,
            "handlers": { "deadlineseconds": Self::UNIT_DEADLINE_SECONDS },
        });
        project.write("server/application.json", &application.to_string())?;
        project.write("server/services/EventsService.go", Self::GO_SERVICE)?;
        project.write(
            "server/controllers/EventsController.go",
            Self::GO_CONTROLLER,
        )?;
        project.write("server/tests/EventsTestSetup.go", Self::GO_SETUP)?;
        project.write("server/tests/EventsServiceTest.go", Self::GO_UNIT)?;
        Ok(project)
    }

    fn write(&self, relative: &str, contents: &str) -> Result<(), Box<dyn Error>> {
        let path = self.project().join(relative);
        std::fs::create_dir_all(path.parent().ok_or("the file has no folder")?)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    fn project(&self) -> PathBuf {
        self.workspace.path().join(Self::PROJECT)
    }

    fn root_url(&self) -> Result<String, Box<dyn Error>> {
        let root = std::fs::canonicalize(self.workspace.path().join(Self::ENGINE_ROOT))?;
        Ok(root.display().to_string())
    }

    fn test(&self) -> Result<(bool, String), Box<dyn Error>> {
        let programs = FakePrograms::new()?;
        programs.write(Self::ENGINE, Self::SLOW_ENGINE)?;
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .arg("test")
            .arg(self.project())
            .env_remove(Self::PROFILE);
        programs.put_first_on_path(&mut command)?;
        let output = command.output()?;
        let report = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok((output.status.success(), report))
    }

    fn write_time_ms(report: &str) -> u64 {
        report
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|event| event["operation"] == Self::WRITE)
            .skip(Self::WARM_UP_WRITES)
            .filter_map(|event| event["call_ms"].as_u64())
            .sum()
    }
}

#[test]
fn kyckr_test_gives_each_store_call_of_a_test_unit_its_own_budget() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(StoreBudgetProject::GO, StoreBudgetProject::GO_VERSION) {
        return Ok(());
    }
    let (passed, report) = StoreBudgetProject::new()?.test()?;
    assert!(passed, "{report}");
    assert_eq!(
        report.matches(StoreBudgetProject::PASSED_CASE).count(),
        StoreBudgetProject::CASES,
        "{report}"
    );
    assert!(
        StoreBudgetProject::write_time_ms(&report) > StoreBudgetProject::STORE_TIMEOUT_MS,
        "all writes together must take longer than the budget of one call: {report}"
    );
    Ok(())
}
