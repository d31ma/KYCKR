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
    const FILE_PATH: &'static str = "server/controllers/PhotoController.go";
    const FILE_CONTROLLER: &'static str = "import (\n\t\"io\"\n\t\"net/http\"\n\t\"strings\"\n)\n\n// @RequestRoute(\"/photo\")\n// @Public\ntype PhotoController struct{}\n\n// @GetRoute\n// @FileAnswer(\"media\")\nfunc (controller *PhotoController) GetPhoto() *http.Response {\n\tbody := io.NopCloser(strings.NewReader(\"a.txt\"))\n\treturn &http.Response{StatusCode: http.StatusOK, Header: http.Header{}, Body: body, ContentLength: 10}\n}\n";
    const FILE_CONTENT: &'static str = "0123456789";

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

    fn file_answer_failures() -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(Self::FILE_PATH, Self::FILE_CONTROLLER)?;
        let media = tempfile::tempdir()?;
        std::fs::write(media.path().join("a.txt"), Self::FILE_CONTENT)?;
        let application =
            serde_json::json!({ "handlers": { "files": { "media": { "folder": media.path() } } } });
        project.write("server/application.json", &application.to_string())?;
        let (mut backend, address) = RunningBackend::ready(project.command(&[]))?;
        let secret = ControlledBackend::secret(&project)?;
        let (status, answer) = ControlledBackend::get(&address, "/photo", Some(&secret))?;
        RunningBackend::terminate(backend.pid());
        let _exited = backend.exit_within(Duration::from_secs(RunningBackend::STOP_SECONDS))?;
        assert_eq!(status, 200, "{answer}");
        assert!(answer.ends_with(Self::FILE_CONTENT), "{answer}");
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

#[test]
fn a_file_answer_with_the_size_of_the_file_writes_no_failure_line() -> TestResult {
    if !HandlerToolchain::checked("go", "version") {
        return Ok(());
    }
    let lines = BodyLengthLog::file_answer_failures()?;
    assert!(lines.is_empty(), "{lines:?}");
    Ok(())
}
