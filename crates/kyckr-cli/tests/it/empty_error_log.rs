use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::time::Duration;

struct EmptyErrorLog;

impl EmptyErrorLog {
    const FILES: [(&'static str, &'static str); 4] = [
        (
            Self::HANDLER,
            r#"import (
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/objects")
// @Public
type ObjectsController struct{}

// @GetRoute("/empty")
func (controller *ObjectsController) GetEmpty() *http.Response {
	return controller.missing("", 0)
}

// @GetRoute("/written")
func (controller *ObjectsController) GetWritten() *http.Response {
	return controller.written(0)
}

// @GetRoute("/streamed")
func (controller *ObjectsController) GetStreamed() *http.Response {
	return controller.written(-1)
}

func (controller *ObjectsController) written(length int64) *http.Response {
	return controller.missing("{\"code\":\"missing\"}", length)
}

func (controller *ObjectsController) missing(text string, length int64) *http.Response {
	header := http.Header{"Content-Type": {"application/json"}}
	body := io.NopCloser(strings.NewReader(text))
	return &http.Response{StatusCode: http.StatusNotFound, Header: header, Body: body, ContentLength: length}
}
"#,
        ),
        (
            "server/controllers/ObjectsErrorHandler.go",
            r#"// @ErrorHandler
type ObjectsErrorHandler struct{}

// @HandlesError
// @ResponseStatus(404)
func (handler *ObjectsErrorHandler) Missing(failure *ObjectMissing) Problem {
	return Problem{Code: "missing"}
}
"#,
        ),
        (
            "server/errors/ObjectMissing.go",
            "type ObjectMissing struct{}\n\nfunc (failure *ObjectMissing) Error() string { return \"missing\" }\n",
        ),
        (
            "server/models/Problem.go",
            "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
        ),
    ];
    const HANDLER: &'static str = "server/controllers/ObjectsController.go";
    const PATHS: [&'static str; 3] = ["/objects/written", "/objects/streamed", "/objects/empty"];
    const EVENT: &'static str = "route.error_answer_empty";
    const LOG_SECONDS: u64 = 10;
    const NOT_FOUND: u16 = 404;

    fn lines() -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
        let project = BackendProject::new()?;
        for (path, source) in Self::FILES {
            project.write(path, source)?;
        }
        let (mut backend, address) = RunningBackend::ready(project.command(&[]))?;
        let secret = ControlledBackend::secret(&project)?;
        for path in Self::PATHS {
            let (status, answer) = ControlledBackend::get(&address, path, Some(&secret))?;
            assert_eq!(status, Self::NOT_FOUND, "{path}: {answer}");
        }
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
}

#[test]
fn only_the_error_answer_without_a_body_writes_a_log_line() -> TestResult {
    if !HandlerToolchain::checked("go", "version") {
        return Ok(());
    }
    let lines = EmptyErrorLog::lines()?;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["method"], "GetEmpty");
    assert_eq!(lines[0]["status"], EmptyErrorLog::NOT_FOUND);
    assert_eq!(lines[0]["handler"], EmptyErrorLog::HANDLER);
    Ok(())
}
