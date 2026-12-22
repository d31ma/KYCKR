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
	"strconv"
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

// @GetRoute("/sized/{declared}/{name}")
// @FileAnswer("media")
func (controller *PhotosController) GetSized(
	// @FromPath
	declared string,
	// @FromPath
	name string,
) *http.Response {
	return controller.sized(http.StatusOK, declared, name)
}

// @GetRoute("/marked/{declared}/{name}")
// @FileAnswer("media")
func (controller *PhotosController) GetMarked(
	// @FromPath
	declared string,
	// @FromPath
	name string,
) *http.Response {
	answer := controller.sized(http.StatusOK, "-1", name)
	answer.Header.Set("content-length", declared)
	return answer
}

// @GetRoute("/busy/{declared}/{name}")
// @FileAnswer("media")
func (controller *PhotosController) GetBusy(
	// @FromPath
	declared string,
	// @FromPath
	name string,
) *http.Response {
	return controller.sized(http.StatusConflict, declared, name)
}

func (controller *PhotosController) sized(status int, declared string, name string) *http.Response {
	length, _ := strconv.ParseInt(declared, 10, 64)
	return &http.Response{StatusCode: status, Header: http.Header{}, Body: io.NopCloser(strings.NewReader(name)), ContentLength: length}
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

    async fn exchange(requests: &[String]) -> Vec<String> {
        let root = tempfile::tempdir().expect("project");
        let media = tempfile::tempdir().expect("media");
        Self::write(root.path(), media.path());
        JsonHttp::exchange_all(root.path(), requests).await
    }

    fn request(method: &str, path: &str) -> String {
        format!("{method} /photos/{path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    }

    fn assert_real_size(answer: &str, body: &str) {
        let (head, sent) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        let head = head.to_ascii_lowercase();
        assert!(head.starts_with("http/1.1 200 "), "{answer}");
        assert!(head.contains("\r\ncontent-length: 10"), "{answer}");
        assert!(!head.contains("transfer-encoding"), "{answer}");
        assert_eq!(sent, body, "{answer}");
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

#[tokio::test]
async fn a_go_file_answer_sends_the_file_whatever_its_content_length_says() {
    if !GoFileAnswers::usable() {
        return;
    }
    let paths = [
        "sized/10/a.txt",
        "sized/5/a.txt",
        "sized/3/a.txt",
        "sized/9000000/a.txt",
        "sized/-1/a.txt",
        "marked/10/a.txt",
        "sized/10/a.txt",
    ];
    let requests = paths.map(|path| GoFileAnswers::request("GET", path));
    for answer in GoFileAnswers::exchange(&requests).await {
        GoFileAnswers::assert_real_size(&answer, GoFileAnswers::CONTENT);
    }
}

#[tokio::test]
async fn a_go_file_answer_with_a_content_length_answers_head_and_a_missing_file() {
    if !GoFileAnswers::usable() {
        return;
    }
    let requests = [
        GoFileAnswers::request("HEAD", "sized/10/a.txt"),
        GoFileAnswers::request("GET", "sized/10/none.txt"),
    ];
    let answers = GoFileAnswers::exchange(&requests).await;
    GoFileAnswers::assert_real_size(&answers[0], "");
    assert!(answers[1].starts_with("HTTP/1.1 404 "), "{}", answers[1]);
}

#[tokio::test]
async fn a_go_file_method_that_answers_an_error_status_keeps_the_length_check() {
    if !GoFileAnswers::usable() {
        return;
    }
    let requests =
        ["busy/5/12345", "busy/99/12345"].map(|path| GoFileAnswers::request("GET", path));
    let answers = GoFileAnswers::exchange(&requests).await;
    assert!(answers[0].starts_with("HTTP/1.1 409 "), "{}", answers[0]);
    assert!(answers[0].ends_with("12345"), "{}", answers[0]);
    let (head, sent) = answers[1].split_once("\r\n\r\n").expect("HTTP answer");
    assert!(head.contains("content-length: 99"), "{}", answers[1]);
    assert!(sent.len() < 99, "{}", answers[1]);
}
