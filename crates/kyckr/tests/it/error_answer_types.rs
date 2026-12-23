#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct AnswerLanguage {
    extension: &'static str,
    program: &'static str,
    version_flag: &'static str,
    types_plain_text: bool,
    controller: &'static str,
    error: &'static str,
    error_handler: &'static str,
    model_file: &'static str,
    model: &'static str,
}

impl AnswerLanguage {
    const ALL: [Self; 4] = [
        Self {
            extension: "go",
            program: "go",
            version_flag: "version",
            types_plain_text: false,
            controller: r#"import (
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/objects")
// @Public
type ObjectsController struct{}

// @PostRoute
func (controller *ObjectsController) PostObject(request *http.Request) *http.Response {
	return controller.answer(request, 0)
}

// @PostRoute("/streamed")
func (controller *ObjectsController) PostStreamed(request *http.Request) *http.Response {
	return controller.answer(request, -1)
}

// @PostRoute("/file")
// @FileAnswer("media")
func (controller *ObjectsController) PostFile(request *http.Request) *http.Response {
	return controller.answer(request, 0)
}

func (controller *ObjectsController) answer(request *http.Request, length int64) *http.Response {
	text, _ := io.ReadAll(request.Body)
	header := http.Header{"X-Answer-Mark": {"kept"}}
	if sent := request.Header.Get("X-Answer-Type"); sent != "" {
		header.Set("Content-Type", sent)
	}
	body := io.NopCloser(strings.NewReader(string(text)))
	return &http.Response{StatusCode: http.StatusNotFound, Header: header, Body: body, ContentLength: length}
}
"#,
            error: "type ObjectMissing struct{}\n\nfunc (failure *ObjectMissing) Error() string { return \"missing\" }\n",
            error_handler: r#"// @ErrorHandler
type ObjectsErrorHandler struct{}

// @HandlesError
// @ResponseStatus(404)
func (handler *ObjectsErrorHandler) Missing(failure *ObjectMissing) Problem {
	return Problem{Code: "missing"}
}
"#,
            model_file: "Problem.go",
            model: "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
        },
        Self {
            extension: "rs",
            program: "cargo",
            version_flag: "--version",
            types_plain_text: false,
            controller: r#"#[RequestRoute("/objects")]
#[Public]
struct ObjectsController {}

impl ObjectsController {
    fn new() -> Self {
        Self {}
    }

    #[PostRoute]
    fn post_object(&self, request: &http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
        let mut answer = http::Response::new(request.body().clone());
        *answer.status_mut() = http::StatusCode::NOT_FOUND;
        answer.headers_mut().insert("x-answer-mark", http::HeaderValue::from_static("kept"));
        if let Some(sent) = request.headers().get("x-answer-type") {
            answer.headers_mut().insert("content-type", sent.clone());
        }
        answer
    }
}
"#,
            error: r#"#[derive(Debug)]
struct ObjectMissing;

impl std::fmt::Display for ObjectMissing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "missing")
    }
}

impl std::error::Error for ObjectMissing {}
"#,
            error_handler: r#"use crate::models::Problem;

#[ErrorHandler]
struct ObjectsErrorHandler {}

impl ObjectsErrorHandler {
    fn new() -> Self {
        Self {}
    }

    #[HandlesError]
    #[ResponseStatus(404)]
    fn missing(&self, error: &ObjectMissing) -> Problem {
        Problem { code: String::from("missing") }
    }
}
"#,
            model_file: "Problem.rs",
            model: "pub struct Problem {\n    pub code: String,\n}\n",
        },
        Self {
            extension: "py",
            program: "python3",
            version_flag: "--version",
            types_plain_text: false,
            controller: r#"from http import HTTPStatus


@request_route("/objects")
@public
class ObjectsController:
    @post_route
    def post_object(self, request) -> tuple[HTTPStatus, dict[str, str], str]:
        headers = self._headers(request.get_header("X-answer-type"))
        return (HTTPStatus.NOT_FOUND, headers, self._text(request.data))

    def _headers(self, sent: str | None) -> dict[str, str]:
        headers = {"x-answer-mark": "kept"}
        if sent is not None:
            headers["content-type"] = sent
        return headers

    def _text(self, data: bytes | None) -> str:
        if data is None:
            return ""
        return data.decode()
"#,
            error: "class ObjectMissing(Exception):\n    pass\n",
            error_handler: r#"from models import Problem


@error_handler
class ObjectsErrorHandler:
    @handles_error
    @response_status(404)
    def missing(self, error: ObjectMissing) -> Problem:
        return Problem("missing")
"#,
            model_file: "Problem.py",
            model: "from dataclasses import dataclass\n\n\n@dataclass\nclass Problem:\n    code: str\n",
        },
        Self {
            extension: "js",
            program: "node",
            version_flag: "--version",
            types_plain_text: true,
            controller: r#"@RequestRoute("/objects")
@Public
export class ObjectsController {
  /**
   * @param {Request} request
   * @returns {Promise<Response>}
   */
  @PostRoute
  async postObject(request) {
    const headers = this.#headers(request.headers.get('x-answer-type'))
    const text = await request.text()
    return new Response(this.#body(text), { status: 404, headers })
  }

  /** @param {string | null} sent */
  #headers(sent) {
    const headers = new Headers({ 'x-answer-mark': 'kept' })
    if (sent !== null) headers.set('content-type', sent)
    return headers
  }

  /** @param {string} text */
  #body(text) {
    if (text === '') return null
    return text
  }
}
"#,
            error: "export default class ObjectMissing extends Error {}\n",
            error_handler: r#"/** @import { Problem } from '/models/Problem.ts' */
@ErrorHandler
export class ObjectsErrorHandler {
  /**
   * @param {ObjectMissing} error
   * @returns {Problem}
   */
  @HandlesError
  @ResponseStatus(404)
  missing(error) {
    return { code: 'missing' }
  }
}
"#,
            model_file: "Problem.ts",
            model: "export interface Problem {\n  code: string;\n}\n",
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no answer language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = ProgramProbe::answers(self.program, self.version_flag);
        Toolchain::checked(self.program, found)
    }

    fn default_type(&self, body: &str) -> &'static str {
        if self.types_plain_text && !body.is_empty() {
            return "text/plain;charset=UTF-8";
        }
        "application/json; charset=utf-8"
    }

    fn write(&self, root: &Path) {
        let files = [
            ("controllers/ObjectsController", self.controller),
            ("controllers/ObjectsErrorHandler", self.error_handler),
            ("errors/ObjectMissing", self.error),
        ];
        for (name, source) in files {
            let path = root.join(format!("server/{name}.{}", self.extension));
            AnswerProject::write_file(&path, source);
        }
        let model = root.join("server/models").join(self.model_file);
        AnswerProject::write_file(&model, self.model);
    }
}

struct AnswerProject;

impl AnswerProject {
    const XML: &'static str = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>";
    const MISMATCH: &'static str = "The answer does not match the declared return type.";
    const XML_TYPE: Option<&'static str> = Some("application/xml");
    const PASSED: [(Option<&'static str>, &'static str); 9] = [
        (Self::XML_TYPE, Self::XML),
        (Some("text/plain"), "No such key."),
        (Some("text/html; charset=utf-8"), "<h1>No such key</h1>"),
        (
            Some("application/xml; profile=\"json\""),
            "<Error>1</Error>",
        ),
        (Self::XML_TYPE, ""),
        (None, ""),
        (None, r#"{"code":"missing"}"#),
        (Some("application/problem+json"), r#"{"code":"missing"}"#),
        (Some("application/json"), r#"{ "code": "missing" }"#),
    ];
    const REFUSED: [(Option<&'static str>, &'static str); 5] = [
        (Some("application/json"), r#"{"reason":1}"#),
        (Some("application/problem+json"), r#"{"reason":2}"#),
        (Some("application/vnd.example+json"), r#"{"reason":3}"#),
        (Some("Application/JSON; charset=utf-8"), r#"{"reason":4}"#),
        (Some("application/json"), "<Error>5</Error>"),
    ];
    const UNTYPED: (Option<&'static str>, &'static str) = (None, Self::XML);

    fn write_file(path: &Path, source: &str) {
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, source).expect("source");
    }

    fn request(path: &str, (sent_type, body): (Option<&str>, &str)) -> String {
        let answer_type = sent_type
            .map(|sent| format!("X-Answer-Type: {sent}\r\n"))
            .unwrap_or_default();
        let length = body.len();
        format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\n{answer_type}Content-Type: text/plain\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
    }

    fn header<'answer>(head: &'answer str, name: &str) -> Option<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    fn assert_passed(
        language: &AnswerLanguage,
        answer: &str,
        (sent_type, body): (Option<&str>, &str),
    ) {
        let label = language.extension;
        let (head, answered) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with("HTTP/1.1 404 "), "{label}: {answer}");
        assert_eq!(
            Self::header(head, "x-answer-mark"),
            Some("kept"),
            "{label}: {answer}"
        );
        assert_eq!(
            Self::header(head, "content-type"),
            Some(sent_type.unwrap_or(language.default_type(body))),
            "{label}: {answer}"
        );
        assert_eq!(answered, body, "{label}: {answer}");
    }

    fn assert_refused(label: &str, answer: &str) {
        assert!(answer.starts_with("HTTP/1.1 500 "), "{label}: {answer}");
        assert!(answer.contains(Self::MISMATCH), "{label}: {answer}");
        assert!(!answer.contains("reason"), "{label}: {answer}");
    }

    fn assert_untyped(language: &AnswerLanguage, answer: &str) {
        if language.types_plain_text {
            return Self::assert_passed(language, answer, Self::UNTYPED);
        }
        Self::assert_refused(language.extension, answer);
    }

    fn requests(path: &str) -> Vec<String> {
        Self::PASSED
            .iter()
            .chain(&Self::REFUSED)
            .chain([&Self::UNTYPED])
            .map(|case| Self::request(path, *case))
            .collect()
    }
}

async fn checks_only_json_error_answers_in(extension: &str) {
    let language = AnswerLanguage::named(extension);
    if !language.available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    language.write(root.path());
    if extension == "go" {
        GoAnswers::write_media(root.path());
    }
    let requests = AnswerProject::requests("/objects");
    let answers = JsonHttp::exchange_all(root.path(), &requests).await;
    let (passed, others) = answers.split_at(AnswerProject::PASSED.len());
    let (refused, untyped) = others.split_at(AnswerProject::REFUSED.len());
    for (case, answer) in AnswerProject::PASSED.iter().zip(passed) {
        AnswerProject::assert_passed(language, answer, *case);
    }
    for answer in refused {
        AnswerProject::assert_refused(extension, answer);
    }
    AnswerProject::assert_untyped(language, &untyped[0]);
}

one_test_per_case!(
    an_error_answer_is_checked_only_when_it_is_json,
    async checks_only_json_error_answers_in,
    all AnswerLanguage::ALL.map(|language| language.extension),
    [
        go => "go",
        rust => "rs",
        python => "py",
        javascript => "js",
    ]
);

struct GoAnswers;

impl GoAnswers {
    fn write_media(root: &Path) {
        let folder = root.join("media");
        std::fs::create_dir_all(&folder).expect("media");
        let application = serde_json::json!({
            "handlers": { "files": { "media": { "folder": folder } } }
        });
        AnswerProject::write_file(
            &root.join("server/application.json"),
            &application.to_string(),
        );
    }

    async fn answers(path: &str, cases: &[(Option<&str>, &str)]) -> Option<Vec<String>> {
        let language = AnswerLanguage::named("go");
        if !language.available() {
            return None;
        }
        let root = tempfile::tempdir().expect("project");
        language.write(root.path());
        Self::write_media(root.path());
        let requests: Vec<String> = cases
            .iter()
            .map(|case| AnswerProject::request(path, *case))
            .collect();
        Some(JsonHttp::exchange_all(root.path(), &requests).await)
    }

    fn assert_streamed(answer: &str, answer_type: &str, body: &str) {
        let lower = answer.to_ascii_lowercase();
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
        assert!(
            lower.contains(&format!("\r\ncontent-type: {answer_type}\r\n")),
            "{answer}"
        );
        assert!(lower.contains("\r\nx-answer-mark: kept\r\n"), "{answer}");
        assert!(answer.contains(body), "{answer}");
    }
}

#[tokio::test]
async fn a_streamed_error_answer_is_not_checked() {
    let json = r#"{"reason":1}"#;
    let cases = [
        (AnswerProject::XML_TYPE, AnswerProject::XML),
        (Some("application/json"), json),
        (None, AnswerProject::XML),
    ];
    let Some(answers) = GoAnswers::answers("/objects/streamed", &cases).await else {
        return;
    };
    GoAnswers::assert_streamed(&answers[0], "application/xml", AnswerProject::XML);
    GoAnswers::assert_streamed(&answers[1], "application/json", json);
    GoAnswers::assert_streamed(&answers[2], "application/octet-stream", AnswerProject::XML);
}

#[tokio::test]
async fn a_file_route_follows_the_same_rule_for_an_error_status() {
    let xml = (AnswerProject::XML_TYPE, AnswerProject::XML);
    let cases = [xml, AnswerProject::REFUSED[0]];
    let Some(answers) = GoAnswers::answers("/objects/file", &cases).await else {
        return;
    };
    AnswerProject::assert_passed(AnswerLanguage::named("go"), &answers[0], xml);
    AnswerProject::assert_refused("file", &answers[1]);
}

struct BuiltInAnswers;

impl BuiltInAnswers {
    const PLAIN: &'static str = "Sign in to call this route.";
    const FILES: [(&'static str, &'static str); 4] = [
        ("server/roles/Admin.go", "type Admin struct{}\n"),
        (
            "server/controllers/AppIdentityProvider.go",
            r#"import "net/http"

// @IdentityProvider
type AppIdentityProvider struct{}

func (provider *AppIdentityProvider) Identify(request *http.Request) (*Identity, error) {
	return provider.find(request.Header.Get("Authorization")), nil
}

func (provider *AppIdentityProvider) find(token string) *Identity {
	if token == "" {
		return nil
	}
	return &Identity{User: "bob", Roles: []string{}}
}
"#,
        ),
        (
            "server/controllers/OrdersController.go",
            r#"// @RequestRoute("/orders")
// @Allow(Admin)
type OrdersController struct{}

// @GetRoute
func (controller *OrdersController) GetOrders() []string {
	return []string{}
}
"#,
        ),
        (
            "server/controllers/OrdersErrorHandler.go",
            r#"import (
	"io"
	"net/http"
	"strings"
)

// @ErrorHandler
type OrdersErrorHandler struct{}

// @HandlesError
func (handler *OrdersErrorHandler) NotAllowed(failure *RoleMissing) *http.Response {
	return handler.answer("<Error><Code>AccessDenied</Code></Error>", 0)
}

// @HandlesError
func (handler *OrdersErrorHandler) SignInNeeded(failure *NotSignedIn) *http.Response {
	return handler.answer("<Error><Code>SignIn</Code></Error>", -1)
}

func (handler *OrdersErrorHandler) answer(text string, length int64) *http.Response {
	header := http.Header{"Content-Type": {"application/xml"}}
	body := io.NopCloser(strings.NewReader(text))
	return &http.Response{StatusCode: http.StatusOK, Header: header, Body: body, ContentLength: length}
}
"#,
        ),
    ];
    const IDENTITY: &'static str = "type Identity struct {\n\tUser string `json:\"user\"`\n\tRoles []string `json:\"roles\"`\n}\n";

    fn write(root: &Path) {
        for (relative, source) in Self::FILES {
            AnswerProject::write_file(&root.join(relative), source);
        }
        AnswerProject::write_file(&root.join("server/models/Identity.go"), Self::IDENTITY);
    }

    fn request(authorization: &str) -> String {
        format!(
            "GET /orders HTTP/1.1\r\nHost: localhost\r\n{authorization}Connection: close\r\n\r\n"
        )
    }
}

#[tokio::test]
async fn an_error_handler_answers_a_built_in_error_in_xml_but_not_as_a_stream() {
    if !AnswerLanguage::named("go").available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    BuiltInAnswers::write(root.path());
    let requests = [
        BuiltInAnswers::request("Authorization: bob\r\n"),
        BuiltInAnswers::request(""),
    ];
    let answers = JsonHttp::exchange_all(root.path(), &requests).await;
    let forbidden = &answers[0];
    assert!(forbidden.starts_with("HTTP/1.1 403 "), "{forbidden}");
    assert!(
        forbidden.contains("content-type: application/xml\r\n"),
        "{forbidden}"
    );
    assert!(
        forbidden.ends_with("\r\n\r\n<Error><Code>AccessDenied</Code></Error>"),
        "{forbidden}"
    );
    let unsigned = &answers[1];
    assert!(unsigned.starts_with("HTTP/1.1 401 "), "{unsigned}");
    assert!(unsigned.ends_with(BuiltInAnswers::PLAIN), "{unsigned}");
}
