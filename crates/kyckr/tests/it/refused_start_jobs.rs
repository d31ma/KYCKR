#![allow(clippy::expect_used)]

use crate::jobs_of_a_person::PersonalJobs;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use serde_json::{Value, json};

struct RefusedStart;

impl RefusedStart {
    const PERSON: &'static str = "ada";
    const PATH: &'static str = "/checked";
    const JOB: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(copied Copy) (Copy, error) {\n\ttime.Sleep(60 * time.Second)\n\treturn copied, nil\n}\n";
    const FILES: [(&'static str, &'static str); 4] = [
        (
            "server/models/Problem.go",
            "type Problem struct {\n\tCode string `json:\"code\"`\n}\n",
        ),
        (
            "server/errors/DiskFull.go",
            "type DiskFull struct{}\n\nfunc (failure *DiskFull) Error() string { return \"PRIVATE_ERROR_SENTINEL\" }\n",
        ),
        (
            "server/controllers/CheckedErrorHandler.go",
            "// @ErrorHandler\ntype CheckedErrorHandler struct{}\n\n// @HandlesError\n// @ResponseStatus(409)\nfunc (handler *CheckedErrorHandler) Full(failure *DiskFull) Problem {\n\treturn Problem{Code: \"disk-full\"}\n}\n",
        ),
        (
            "server/controllers/CheckedController.go",
            "import \"errors\"\n\n// @RequestRoute(\"/checked\")\n// @SignedIn\ntype CheckedController struct{}\n\n// @PostRoute\n// @StartsJob(\"copy\")\nfunc (controller *CheckedController) PostChecked(\n\t// @FromBody\n\tinput Copy,\n) (Copy, error) {\n\tswitch input.Title {\n\tcase \"full\":\n\t\treturn input, &DiskFull{}\n\tcase \"broken\":\n\t\treturn input, errors.New(\"PRIVATE_ERROR_SENTINEL\")\n\t}\n\treturn input, nil\n}\n",
        ),
    ];

    const OWN_TEXT: (&'static str, &'static str) = (
        "server/controllers/CheckedErrorHandler.go",
        "import (\n\t\"io\"\n\t\"net/http\"\n\t\"strings\"\n)\n\n// @ErrorHandler\ntype CheckedErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *CheckedErrorHandler) Full(failure *DiskFull) *http.Response {\n\theader := http.Header{\"Content-Type\": []string{\"text/plain\"}}\n\tbody := `refused`\n\treturn &http.Response{StatusCode: http.StatusCreated, Header: header, Body: io.NopCloser(strings.NewReader(body))}\n}\n",
    );

    const OWN_MODEL: (&'static str, &'static str) = (
        "server/controllers/CheckedErrorHandler.go",
        "import (\n\t\"io\"\n\t\"net/http\"\n\t\"strings\"\n)\n\n// @ErrorHandler\ntype CheckedErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *CheckedErrorHandler) Full(failure *DiskFull) *http.Response {\n\theader := http.Header{\"Content-Type\": []string{\"application/json\"}}\n\tbody := `{\"title\":\"wrong\",\"secret\":\"\"}`\n\treturn &http.Response{StatusCode: http.StatusCreated, Header: header, Body: io.NopCloser(strings.NewReader(body))}\n}\n",
    );

    const OWN_OK: (&'static str, &'static str) = (
        "server/controllers/CheckedErrorHandler.go",
        "import (\n\t\"io\"\n\t\"net/http\"\n\t\"strings\"\n)\n\n// @ErrorHandler\ntype CheckedErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *CheckedErrorHandler) Full(failure *DiskFull) *http.Response {\n\theader := http.Header{\"Content-Type\": []string{\"application/json\"}}\n\tbody := `{\"title\":\"plain\",\"secret\":\"\"}`\n\treturn &http.Response{StatusCode: http.StatusOK, Header: header, Body: io.NopCloser(strings.NewReader(body))}\n}\n",
    );

    const OWN_STATUS: (&'static str, &'static str) = (
        "server/controllers/CheckedController.go",
        "// @RequestRoute(\"/checked\")\n// @SignedIn\ntype CheckedController struct{}\n\n// @PostRoute\n// @StartsJob(\"copy\")\n// @ResponseStatus(201)\nfunc (controller *CheckedController) PostChecked(\n\t// @FromBody\n\tinput Copy,\n) (Copy, error) {\n\treturn input, nil\n}\n",
    );

    const RUST_FILES: [(&'static str, &'static str); 6] = [
        (
            "server/models/Copy.rs",
            "pub struct Copy {\n    pub title: String,\n    pub secret: String,\n}\n",
        ),
        (
            "server/models/Problem.rs",
            "pub struct Problem {\n    pub code: String,\n}\n",
        ),
        (
            "server/errors/DiskFull.rs",
            "#[derive(Debug)]\npub struct DiskFull;\n\nimpl std::fmt::Display for DiskFull {\n    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        formatter.write_str(\"PRIVATE_ERROR_SENTINEL\")\n    }\n}\n\nimpl std::error::Error for DiskFull {}\n",
        ),
        (
            "server/controllers/CheckedErrorHandler.rs",
            "use crate::models::Problem;\n\n#[ErrorHandler]\nstruct CheckedErrorHandler {}\n\nimpl CheckedErrorHandler {\n    fn new() -> Self {\n        Self {}\n    }\n\n    #[HandlesError]\n    #[ResponseStatus(409)]\n    fn full(&self, failure: &DiskFull) -> Problem {\n        Problem { code: String::from(\"disk-full\") }\n    }\n}\n",
        ),
        (
            "server/controllers/CheckedController.rs",
            "use crate::models::Copy;\n\n#[RequestRoute(\"/checked\")]\n#[SignedIn]\nstruct CheckedController {}\n\nimpl CheckedController {\n    fn new() -> Self {\n        Self {}\n    }\n\n    #[PostRoute]\n    #[StartsJob(\"copy\")]\n    fn post_checked(&self, #[FromBody] input: Copy) -> Result<Copy, Box<dyn std::error::Error>> {\n        match input.title.as_str() {\n            \"full\" => Err(Box::new(DiskFull)),\n            \"broken\" => Err(Box::new(std::io::Error::other(\"PRIVATE_ERROR_SENTINEL\"))),\n            _ => Ok(input),\n        }\n    }\n}\n",
        ),
        (
            "server/workers/copy.ts",
            "@Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":1})\nexport class Handler {\n  static async POST(copy: Copy) {\n    await new Promise((done) => setTimeout(done, 60000))\n    return { ok: copy.title }\n  }\n}\n",
        ),
    ];

    fn usable() -> bool {
        Toolchain::checked("go", ProgramProbe::answers("go", "version"))
    }

    async fn serve(more: &[(&'static str, &'static str)]) -> PersonalJobs {
        let mut files = Self::FILES.to_vec();
        files.extend(more);
        files.push(("server/workers/copy.go", Self::JOB));
        Self::serve_files(&files).await
    }

    async fn serve_files(files: &[(&str, &str)]) -> PersonalJobs {
        PersonalJobs::serve_files(files, &json!({ "titlefield": "title" })).await
    }

    async fn ask(app: &PersonalJobs, title: &str) -> (u16, Value) {
        let input = json!({ "title": title, "secret": "" }).to_string();
        let (status, body) = app.ask("POST", Self::PATH, Self::PERSON, &input).await;
        assert!(!body.contains("PRIVATE_ERROR_SENTINEL"), "{body}");
        let answer = serde_json::from_str(&body).unwrap_or(Value::String(body));
        (status, answer)
    }

    async fn proves_no_start(error_method: (&'static str, &'static str)) {
        if !Self::usable() {
            return;
        }
        let app = Self::serve(&[error_method]).await;
        let (status, answer) = Self::ask(&app, "full").await;
        assert_eq!(status, 500, "{answer}");
        assert_eq!(app.records(), 0);
        assert_eq!(app.list(Self::PERSON).await, Vec::<Value>::new());
        let (status, answer) = Self::ask(&app, "fits").await;
        assert_eq!(status, 202, "{answer}");
    }

    async fn proves_a_refusal_takes_no_place(app: &PersonalJobs) {
        let (status, answer) = Self::ask(app, "full").await;
        assert_eq!((status, &answer), (409, &json!({ "code": "disk-full" })));
        let (status, answer) = Self::ask(app, "broken").await;
        assert_eq!(status, 500, "{answer}");
        assert_eq!(answer.get("id"), None, "{answer}");
        assert_eq!(app.records(), 0);
        assert_eq!(app.list(Self::PERSON).await, Vec::<Value>::new());
        let (status, answer) = Self::ask(app, "fits").await;
        assert_eq!(status, 202, "{answer}");
        let listed = app.list(Self::PERSON).await;
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0]["id"], answer["id"]);
        assert_eq!(listed[0]["title"], "fits");
    }
}

#[tokio::test]
async fn a_go_start_route_that_returns_an_error_starts_no_job_and_takes_no_place() {
    if !RefusedStart::usable() {
        return;
    }
    let app = RefusedStart::serve(&[]).await;
    RefusedStart::proves_a_refusal_takes_no_place(&app).await;
}

#[tokio::test]
async fn a_rust_start_route_that_returns_an_error_starts_no_job_and_takes_no_place() {
    if !Toolchain::checked("rustc", ProgramProbe::answers("rustc", "--version")) {
        return;
    }
    let app = RefusedStart::serve_files(&RefusedStart::RUST_FILES).await;
    RefusedStart::proves_a_refusal_takes_no_place(&app).await;
}

#[tokio::test]
async fn an_error_method_that_answers_text_with_a_success_status_starts_no_job() {
    RefusedStart::proves_no_start(RefusedStart::OWN_TEXT).await;
}

#[tokio::test]
async fn an_error_method_that_answers_the_job_model_with_a_success_status_starts_no_job() {
    RefusedStart::proves_no_start(RefusedStart::OWN_MODEL).await;
}

#[tokio::test]
async fn an_error_method_that_answers_the_job_model_with_status_200_starts_no_job() {
    RefusedStart::proves_no_start(RefusedStart::OWN_OK).await;
}

#[tokio::test]
async fn a_start_route_with_its_own_success_status_still_starts_its_job() {
    if !RefusedStart::usable() {
        return;
    }
    let app = RefusedStart::serve(&[RefusedStart::OWN_STATUS]).await;
    let (status, answer) = RefusedStart::ask(&app, "fits").await;
    assert_eq!(status, 202, "{answer}");
    assert_eq!(app.list(RefusedStart::PERSON).await.len(), 1);
}
