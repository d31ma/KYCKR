#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct GoFileAnswers;

impl GoFileAnswers {
    const CONTENT: &'static str = "0123456789";
    const SECRET: &'static str = "PRIVATE_ERROR_SENTINEL";
    const FILES: [(&'static str, &'static str); 4] = [
        (
            "server/models/Problem.go",
            "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
        ),
        (
            "server/errors/PhotoMissing.go",
            "type PhotoMissing struct{}\n\nfunc (failure *PhotoMissing) Error() string { return \"PRIVATE_ERROR_SENTINEL\" }\n",
        ),
        (
            "server/controllers/PhotosErrorHandler.go",
            r#"// @ErrorHandler
type PhotosErrorHandler struct{}

// @HandlesError
// @ResponseStatus(410)
func (handler *PhotosErrorHandler) Missing(failure *PhotoMissing) Problem {
	return Problem{Code: "photo-missing"}
}
"#,
        ),
        (
            "server/controllers/PhotosController.go",
            r#"import (
	"errors"
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/photos")
// @Public
type PhotosController struct{}

// @GetRoute("/text/{name}")
// @FileAnswer("media")
func (controller *PhotosController) GetText(
	// @FromPath
	name string,
) (string, error) {
	return name, controller.failure(name)
}

// @GetRoute("/native/{name}")
// @FileAnswer("media")
func (controller *PhotosController) GetNative(
	// @FromPath
	name string,
) (*http.Response, error) {
	return controller.native(name, controller.failure(name))
}

func (controller *PhotosController) native(name string, failure error) (*http.Response, error) {
	if failure != nil {
		return nil, failure
	}
	header := http.Header{"X-Own": []string{"kept"}}
	return &http.Response{StatusCode: http.StatusOK, Header: header, Body: io.NopCloser(strings.NewReader(name))}, nil
}

func (controller *PhotosController) failure(name string) error {
	switch name {
	case "missing":
		return &PhotoMissing{}
	case "broken":
		return errors.New("PRIVATE_ERROR_SENTINEL")
	}
	return nil
}
"#,
        ),
    ];

    fn usable() -> bool {
        Toolchain::checked("go", ProgramProbe::answers("go", "version"))
    }

    fn write(root: &Path, media: &Path) {
        for (relative, source) in Self::FILES {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
        std::fs::write(media.join("a.txt"), Self::CONTENT).expect("media file");
        let application = serde_json::json!({
            "handlers": { "files": { "media": { "folder": media } } }
        });
        std::fs::write(
            root.join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
    }

    async fn answers(form: &str) -> Vec<String> {
        let root = tempfile::tempdir().expect("project");
        let media = tempfile::tempdir().expect("media");
        Self::write(root.path(), media.path());
        let paths = ["a.txt", "missing", "broken"].map(|name| format!("/photos/{form}/{name}"));
        JsonHttp::get_all(root.path(), &paths.each_ref().map(String::as_str)).await
    }

    fn verify(answers: &[String]) {
        let [file, handled, unhandled] = answers else {
            panic!("three answers expected: {answers:?}");
        };
        assert!(file.starts_with("HTTP/1.1 200 "), "{file}");
        assert!(file.ends_with(Self::CONTENT), "{file}");
        assert!(handled.starts_with("HTTP/1.1 410 "), "{handled}");
        assert!(handled.contains(r#""code":"photo-missing""#), "{handled}");
        assert!(unhandled.starts_with("HTTP/1.1 500 "), "{unhandled}");
        for answer in answers {
            assert!(!answer.contains(Self::SECRET), "{answer}");
        }
    }
}

#[tokio::test]
async fn a_go_file_answer_may_return_a_path_and_an_error() {
    if !GoFileAnswers::usable() {
        return;
    }
    GoFileAnswers::verify(&GoFileAnswers::answers("text").await);
}

#[tokio::test]
async fn a_go_file_answer_may_return_a_native_response_and_an_error() {
    if !GoFileAnswers::usable() {
        return;
    }
    let answers = GoFileAnswers::answers("native").await;
    GoFileAnswers::verify(&answers);
    assert!(
        answers[0].to_ascii_lowercase().contains("x-own: kept"),
        "{}",
        answers[0]
    );
}
