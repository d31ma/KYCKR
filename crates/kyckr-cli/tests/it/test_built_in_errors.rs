use crate::application_settings::ApplicationSettings;
use crate::coverage_project::CoverageProject;
use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

struct TestBuiltInErrors {
    extension: &'static str,
    program: &'static str,
    files: &'static [(&'static str, &'static str)],
    passed_case: &'static str,
}

impl TestBuiltInErrors {
    const GO: Self = Self {
        extension: "go",
        program: "go",
        files: &[
            (
                "server/application.json",
                "{\"visibility\":{\"check\":false}}",
            ),
            (
                "server/controllers/StatusController.go",
                "// @RequestRoute(\"/status\")\n// @Public\ntype StatusController struct {\n}\n\n// @GetRoute\nfunc (controller *StatusController) GetStatus() any {\n\treturn []int{1, 2}\n}\n",
            ),
            (
                "server/models/Problem.go",
                "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
            ),
            (
                "server/controllers/OrdersErrorHandler.go",
                "// @ErrorHandler\ntype OrdersErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *OrdersErrorHandler) SignInNeeded(failure *NotSignedIn) Problem {\n\treturn Problem{Code: failure.Reference}\n}\n",
            ),
            (
                "server/tests/OrdersTestSetup.go",
                "// @TestSetup\ntype OrdersTestSetup struct{}\n\nfunc (OrdersTestSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {\n\treturn NewBehaviorConfiguration(), nil\n}\n",
            ),
            (
                "server/tests/OrdersErrorHandlerTest.go",
                "// @Test(OrdersTestSetup, {\"partition\":\"tests\"})\ntype OrdersErrorHandlerTest struct {\n\tbehaviors *BehaviorContext\n}\n\nfunc (test *OrdersErrorHandlerTest) TestSignInNeeded() {\n\tanswer := (&OrdersErrorHandler{}).SignInNeeded(&NotSignedIn{Reference: \"r1\"})\n\tAssert.IsTrue(answer.Code == \"r1\", \"answered\")\n}\n",
            ),
        ],
        passed_case: "  ok  OrdersErrorHandlerTest.TestSignInNeeded",
    };
    const GO_BOTH_TYPES: Self = Self {
        extension: "go",
        program: "go",
        files: &[
            Self::GO.files[0],
            Self::GO.files[1],
            Self::GO.files[2],
            (
                "server/controllers/AccessErrorHandler.go",
                "// @ErrorHandler\ntype AccessErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *AccessErrorHandler) SignInNeeded(failure *NotSignedIn) Problem {\n\treturn Problem{Code: failure.Reference}\n}\n\n// @HandlesError\nfunc (handler *AccessErrorHandler) RoleNeeded(failure *RoleMissing) Problem {\n\treturn Problem{Code: failure.Reference}\n}\n",
            ),
            Self::GO.files[4],
            (
                "server/tests/StatusControllerTest.go",
                "// @Test(OrdersTestSetup, {\"partition\":\"tests\"})\ntype StatusControllerTest struct {\n\tbehaviors *BehaviorContext\n}\n\nfunc (test *StatusControllerTest) TestStatus() {\n\tAssert.IsTrue((&StatusController{}).GetStatus() != nil, \"answered\")\n}\n",
            ),
        ],
        passed_case: "  ok  StatusControllerTest.TestStatus",
    };
    const PYTHON: Self = Self {
        extension: "py",
        program: "python3",
        files: &[
            (
                "server/application.json",
                "{\"visibility\":{\"check\":false}}",
            ),
            (
                "server/controllers/StatusController.py",
                "@RequestRoute(\"/status\")\n@Public\nclass StatusController:\n    @GetRoute\n    async def get_status(self) -> str:\n        return 'ok'\n",
            ),
            (
                "server/models/Problem.py",
                "from dataclasses import dataclass\n\n\n@dataclass\nclass Problem:\n    code: str\n",
            ),
            (
                "server/controllers/OrdersErrorHandler.py",
                "from models import Problem\n\n\n@ErrorHandler\nclass OrdersErrorHandler:\n    @HandlesError\n    def sign_in_needed(self, error: NotSignedIn) -> Problem:\n        return Problem(error.reference)\n",
            ),
            (
                "server/tests/OrdersTestSetup.py",
                "@TestSetup\nclass OrdersTestSetup:\n    @staticmethod\n    def configure(execution):\n        return {}\n",
            ),
            (
                "server/tests/OrdersErrorHandlerTest.py",
                "@Test(OrdersTestSetup, {\"partition\":\"tests\"})\nclass OrdersErrorHandlerTest:\n    async def test_sign_in_needed(self):\n        answer = OrdersErrorHandler().sign_in_needed(NotSignedIn({\"reference\": \"r1\"}))\n        Assert.is_true(answer.code == \"r1\", 'answered')\n",
            ),
        ],
        passed_case: "  ok  OrdersErrorHandlerTest.test_sign_in_needed",
    };

    const PYTHON_SNAKE_CASE: Self = Self {
        extension: "py",
        program: "python3",
        files: &[
            Self::PYTHON.files[0],
            Self::PYTHON.files[1],
            Self::PYTHON.files[2],
            (
                "server/controllers/OrdersErrorHandler.py",
                "from models import Problem\n\n\n@error_handler\nclass OrdersErrorHandler:\n    @handles_error\n    def sign_in_needed(self, error: NotSignedIn) -> Problem:\n        return Problem(error.reference)\n",
            ),
            Self::PYTHON.files[4],
            Self::PYTHON.files[5],
        ],
        passed_case: Self::PYTHON.passed_case,
    };

    fn check(&self) -> TestResult {
        if !CoverageProject::available(self.program) {
            eprintln!(
                "skipping built-in errors in {}: {} is unavailable",
                self.extension, self.program
            );
            return Ok(());
        }
        let project = CoverageProject::new()?;
        for (relative, contents) in self.files {
            project.write(relative, contents)?;
        }
        ApplicationSettings::allow_a_slow_disk(project.path())?;
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg("test")
            .arg(project.path())
            .output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stdout.contains(self.passed_case),
            "{}: {stdout}\n{stderr}",
            self.extension
        );
        assert!(
            stdout.contains("1 passed, 0 failed."),
            "{}: {stdout}\n{stderr}",
            self.extension
        );
        Ok(())
    }
}

#[test]
fn a_go_test_unit_builds_when_an_error_handler_names_a_built_in_error() -> TestResult {
    TestBuiltInErrors::GO.check()
}

#[test]
fn a_go_test_unit_builds_beside_an_error_handler_that_names_both_built_in_errors() -> TestResult {
    TestBuiltInErrors::GO_BOTH_TYPES.check()
}

#[test]
fn a_python_test_unit_can_name_the_built_in_error_its_error_handler_takes() -> TestResult {
    TestBuiltInErrors::PYTHON.check()
}

#[test]
fn a_python_test_unit_can_name_the_built_in_error_of_a_snake_case_error_method() -> TestResult {
    TestBuiltInErrors::PYTHON_SNAKE_CASE.check()
}
