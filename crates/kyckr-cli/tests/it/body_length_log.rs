use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::time::Duration;

struct BodyLengthLog;

impl BodyLengthLog {
    const PATH: &'static str = "server/controllers/SizedController.go";
    const CONTROLLER: &'static str = "import (\n\t\"io\"\n\t\"net/http\"\n\t\"strconv\"\n\t\"strings\"\n)\n\n// @RequestRoute(\"/sized\")\n// @Public\ntype SizedController struct{}\n\n// @GetRoute(\"/{declared}\")\nfunc (controller *SizedController) GetSized(\n\t// @FromPath\n\tdeclared string,\n) *http.Response {\n\tlength, _ := strconv.ParseInt(declared, 10, 64)\n\tbody := io.NopCloser(strings.NewReader(\"twelve bytes\"))\n\treturn &http.Response{StatusCode: http.StatusOK, Header: http.Header{}, Body: body, ContentLength: length}\n}\n";
    const ROUTE: &'static str = "/sized/_declared";
    const EVENT: &'static str = "handler.body_failed";
    const CODE: &'static str = "KY2241";
    const LOG_SECONDS: u64 = 10;

    fn failure_lines(declared: &str) -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(Self::PATH, Self::CONTROLLER)?;
        let (mut backend, address) = RunningBackend::ready(project.command(&[]))?;
        let secret = ControlledBackend::secret(&project)?;
        let path = format!("/sized/{declared}");
        let _cut_answer = ControlledBackend::get(&address, &path, Some(&secret));
        backend.wait_for(Self::EVENT, Duration::from_secs(Self::LOG_SECONDS))?;
        RunningBackend::terminate(backend.pid());
        let _exited = backend.exit_within(Duration::from_secs(RunningBackend::STOP_SECONDS))?;
        Ok(Self::events(&backend.all_lines()))
    }

    fn events(lines: &[String]) -> Vec<serde_json::Value> {
        lines
            .iter()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|event| event["event"] == Self::EVENT)
            .collect()
    }

    fn assert_one_line(declared: &str, message: &str) -> TestResult {
        let lines = Self::failure_lines(declared)?;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["diagnostic_codes"][0], Self::CODE);
        assert_eq!(lines[0]["message"], message);
        assert_eq!(lines[0]["route"], Self::ROUTE);
        assert_eq!(lines[0]["handler"], Self::PATH);
        Ok(())
    }
}

#[test]
fn a_body_shorter_than_its_length_writes_one_log_line() -> TestResult {
    if !HandlerToolchain::checked("go", "version") {
        return Ok(());
    }
    BodyLengthLog::assert_one_line(
        "20",
        "The handler body ended after 12 bytes, but its content-length is 20.",
    )
}

#[test]
fn a_body_longer_than_its_length_writes_one_log_line() -> TestResult {
    if !HandlerToolchain::checked("go", "version") {
        return Ok(());
    }
    BodyLengthLog::assert_one_line(
        "5",
        "The handler body is longer than its content-length of 5.",
    )
}
