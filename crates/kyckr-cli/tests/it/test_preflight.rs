use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::process::Output;

struct TestPreflight;

impl TestPreflight {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const MISSING_PROGRAM: &'static str = "missing-gateway-program-for-a-test";
    const MISSING_TOOL: &'static str = "KY2112";
    const GATEWAY_FILES: [(&'static str, &'static str); 6] = [
        ("server/helpers/report.py", "print(1)\n"),
        (
            "server/remotes/ReportClient.js",
            "@HTTPClient\nclass ReportClient {\n  @Gateway({\"command\":[\"missing-gateway-program-for-a-test\",\"server/helpers/report.py\"]})\n  async summarize(period) {}\n}\n",
        ),
        (
            "server/services/ReportService.js",
            "@Service()\nclass ReportService {\n  @Needs()\n  reportClient;\n  total() { return this.reportClient.summarize('q3'); }\n}\n",
        ),
        (
            "server/controllers/ReportController.js",
            "@RequestRoute(\"/api/report\")\n@Public\nclass ReportController {\n  /** @type {ReportService} */\n  @Needs\n  reportService;\n\n  /** @returns {Promise<number>} */\n  @GetRoute\n  async getReport() { return this.reportService.total(); }\n}\n",
        ),
        (
            "server/tests/ReportTestConfiguration.js",
            "@TestSetup()\nclass ReportTestConfiguration {\n  static configure() { return {}; }\n}\n",
        ),
        (
            "server/tests/ReportServiceTest.js",
            "@Test(ReportTestConfiguration)\nexport default class ReportServiceTest {\n  async testTotal() {\n    Assert.equals(1, await this.construct(ReportService).total());\n  }\n}\n",
        ),
    ];
    const CRASH_FILES: [(&'static str, &'static str); 3] = [
        (
            "server/tests/UnitTestSetup.js",
            "@TestSetup()\nclass UnitTestSetup {\n  static configure() { return {}; }\n}\n",
        ),
        (
            "server/tests/ACrashTest.js",
            "@Test(UnitTestSetup)\nexport default class ACrashTest {\n  async testExits() {\n    Assert.equals(1, 1)\n    process.exit(3)\n  }\n}\n",
        ),
        (
            "server/tests/BOkTest.js",
            "@Test(UnitTestSetup)\nexport default class BOkTest {\n  async testPasses() {\n    Assert.equals(1, 1)\n  }\n}\n",
        ),
    ];
    const CRASHED_UNIT: &'static str = "FAIL server/tests/ACrashTest.js: KY2104";
    const PASSED_UNIT: &'static str = "ok  BOkTest.testPasses";
    const SUMMARY: &'static str = "1 passed, 1 failed.";
    const CASES_FAILED: &'static str = "YC2020";

    fn kyckr_test(files: &[(&str, &str)]) -> Result<(Output, String), Box<dyn Error>> {
        let project = HandlerProject::new()?;
        project.write_status_controller()?;
        for (relative, contents) in files {
            project.write(relative, contents)?;
        }
        let output = project.kyckr_test().output()?;
        let printed = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok((output, printed))
    }
}

#[test]
fn test_preflight_requires_the_programs_that_gateways_name() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(TestPreflight::NODE, TestPreflight::VERSION_FLAG) {
        return Ok(());
    }
    let (output, printed) = TestPreflight::kyckr_test(&TestPreflight::GATEWAY_FILES)?;
    assert!(!output.status.success(), "{printed}");
    assert!(printed.contains(TestPreflight::MISSING_TOOL), "{printed}");
    assert!(
        printed.contains(TestPreflight::MISSING_PROGRAM),
        "{printed}"
    );
    Ok(())
}

#[test]
fn a_crashing_test_unit_fails_alone_and_the_run_still_reports_every_unit()
-> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(TestPreflight::NODE, TestPreflight::VERSION_FLAG) {
        return Ok(());
    }
    let (output, printed) = TestPreflight::kyckr_test(&TestPreflight::CRASH_FILES)?;
    assert!(!output.status.success(), "{printed}");
    assert!(printed.contains(TestPreflight::CRASHED_UNIT), "{printed}");
    assert!(printed.contains(TestPreflight::PASSED_UNIT), "{printed}");
    assert!(printed.contains(TestPreflight::SUMMARY), "{printed}");
    assert!(printed.contains(TestPreflight::CASES_FAILED), "{printed}");
    Ok(())
}
