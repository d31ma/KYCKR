use crate::test_requirements::TestRequirements;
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

    const GO_UNIT: &'static str = "import \"time\"

// @Test(EventsTestSetup, {\"partition\":\"tests\"})
type EventsServiceTest struct {
	behaviors *BehaviorContext
}

func (test *EventsServiceTest) writesForOneSecond() bool {
	if (DataSource{}).CreateCollection(\"hd-events\") != nil {
		return false
	}
	started := time.Now()
	for number := 0; time.Since(started) < time.Second; number++ {
		if (&EventsService{}).Write(number) != nil {
			return false
		}
	}
	return true
}

func (test *EventsServiceTest) TestTheFirstSecondOfWrites() {
	Assert.IsTrue(test.writesForOneSecond(), \"every write saved\")
}

func (test *EventsServiceTest) TestTheSecondSecondOfWrites() {
	Assert.IsTrue(test.writesForOneSecond(), \"every write saved\")
}

func (test *EventsServiceTest) TestTheThirdSecondOfWrites() {
	Assert.IsTrue(test.writesForOneSecond(), \"every write saved\")
}

func (test *EventsServiceTest) TestTheFourthSecondOfWrites() {
	Assert.IsTrue(test.writesForOneSecond(), \"every write saved\")
}

func (test *EventsServiceTest) TestTheFifthSecondOfWrites() {
	Assert.IsTrue(test.writesForOneSecond(), \"every write saved\")
}
";
    const ENGINE_ROOT: &'static str = "engine-root";
    const PROJECT: &'static str = "project";
    const GO: &'static str = "go";
    const GO_VERSION: &'static str = "version";
    const ENGINE_VERSION: &'static str = "--version";
    const STORE_TIMEOUT_MS: u64 = 3000;
    const PROFILE: &'static str = "YON_PROFILE";
    const SPENT: &'static str = "store-time budget is spent";
    const PASSED_CASE: &'static str = "ok  EventsServiceTest.";
    const CASES: usize = 5;

    fn new() -> Result<Self, Box<dyn Error>> {
        let workspace = tempfile::tempdir()?;
        std::fs::create_dir_all(workspace.path().join(Self::ENGINE_ROOT))?;
        let project = Self { workspace };
        let datasource = serde_json::json!({
            "driver": "byckr",
            "url": project.root_url()?,
            "timeout": Self::STORE_TIMEOUT_MS,
        });
        let application = serde_json::json!({ "datasource": datasource });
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
        let url = root.display().to_string().replace('\\', "/");
        Ok(url.strip_prefix("//?/").unwrap_or(&url).to_owned())
    }

    fn tools_present() -> bool {
        let engine = Self::runs(kyckr::StorageProgram::name(), Self::ENGINE_VERSION);
        let go = Self::runs(Self::GO, Self::GO_VERSION);
        assert!(
            (engine && go) || !TestRequirements::storage(),
            "{} and go are required on this runner",
            kyckr::StorageProgram::name()
        );
        engine && go
    }

    fn runs(program: &str, argument: &str) -> bool {
        Command::new(program)
            .arg(argument)
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn test(&self) -> Result<(bool, String), Box<dyn Error>> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .arg("test")
            .arg(self.project())
            .env_remove(Self::PROFILE);
        let output = command.output()?;
        let report = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok((output.status.success(), report))
    }
}

#[test]
fn kyckr_test_gives_each_store_call_of_a_test_unit_its_own_budget() -> Result<(), Box<dyn Error>> {
    if !StoreBudgetProject::tools_present() {
        return Ok(());
    }
    let (passed, report) = StoreBudgetProject::new()?.test()?;
    assert!(passed, "{report}");
    assert!(!report.contains(StoreBudgetProject::SPENT), "{report}");
    assert_eq!(
        report.matches(StoreBudgetProject::PASSED_CASE).count(),
        StoreBudgetProject::CASES,
        "{report}"
    );
    Ok(())
}
