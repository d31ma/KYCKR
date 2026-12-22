#![allow(clippy::expect_used)]

use kyckr::{
    HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
    YonIsolationPolicy,
};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use yckr_contracts::{HandlerRequest, HttpMethod};

struct GoCgo;

impl GoCgo {
    const HANDLER_PATH: &str = "server/workers/length.go";
    const HANDLER: &str = r#"// #include <string.h>
import "C"

import "net/http"

type Handler struct{}

func (Handler) POST(request *http.Request) any {
	text := C.CString("seven!!")
	return map[string]int{"length": int(C.strlen(text))}
}
"#;
    const APPLICATION_PATH: &str = "server/application.json";
    const CGO_ON: &str = r#"{"yon":{"handlers":{"go":{"cgo":true}}}}"#;
    const CGO_WORD: &str = r#"{"yon":{"handlers":{"go":{"cgo":"yes"}}}}"#;

    fn go_usable() -> bool {
        let found = Command::new("go")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        crate::support::toolchain::Toolchain::checked("go", found)
    }

    fn write(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, contents).expect("file");
    }

    fn project(application: Option<&str>) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        Self::write(root.path(), Self::HANDLER_PATH, Self::HANDLER);
        if let Some(text) = application {
            Self::write(root.path(), Self::APPLICATION_PATH, text);
        }
        root
    }

    fn supervisor() -> HandlerSupervisor {
        HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation: YonIsolationPolicy::Process,
            default_timeout: Duration::from_secs(60),
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor")
    }

    async fn outcome(root: &tempfile::TempDir) -> Result<String, String> {
        let source = HandlerSource::discover(root.path(), Self::HANDLER_PATH)
            .map_err(|failure| failure.to_string())?;
        let request = HandlerRequest::route("cgo", "/length", HttpMethod::Post);
        let response = Self::supervisor()
            .invoke(&source, &request, &HandlerCancellation::default())
            .await
            .map_err(|failure| failure.to_string())?;
        Ok(response.body.map(|body| body.data).unwrap_or_default())
    }
}

#[tokio::test]
async fn a_go_handler_that_imports_c_without_the_property_fails_with_ky1378() {
    if !GoCgo::go_usable() {
        return;
    }
    let root = GoCgo::project(None);
    let failure = GoCgo::outcome(&root).await.expect_err("cgo is off");
    assert!(failure.contains("KY1378"), "{failure}");
    assert!(failure.contains("yon.handlers.go.cgo"), "{failure}");
    assert!(failure.contains("length.go"), "{failure}");
}

#[tokio::test]
async fn a_go_handler_with_cgo_on_builds_and_answers() {
    if !GoCgo::go_usable() {
        return;
    }
    let root = GoCgo::project(Some(GoCgo::CGO_ON));
    let body = GoCgo::outcome(&root).await.expect("cgo handler answers");
    let value: serde_json::Value = serde_json::from_str(&body).expect("JSON answer");
    assert_eq!(value["length"], 7, "{body}");
}

#[tokio::test]
async fn a_cgo_property_that_is_not_true_or_false_is_refused() {
    if !GoCgo::go_usable() {
        return;
    }
    let root = GoCgo::project(Some(GoCgo::CGO_WORD));
    let failure = GoCgo::outcome(&root).await.expect_err("not a switch");
    assert!(failure.contains("yon.handlers.go.cgo"), "{failure}");
    assert!(failure.contains("true or false"), "{failure}");
}
