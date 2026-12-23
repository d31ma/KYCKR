#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct VoidLanguage {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    controller: &'static str,
}

impl VoidLanguage {
    const ALL: [Self; 15] = [
        Self {
            extension: "java",
            programs: &[("java", "-version"), ("javac", "-version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    void getObject() {
    }
}
"#,
        },
        Self {
            extension: "groovy",
            programs: &[("java", "-version"), ("groovyc", "--version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    void getObject() {
    }
}
"#,
        },
        Self {
            extension: "hpp",
            programs: &[("clang++", "--version")],
            controller: r#"#pragma once

class [[RequestRoute("/objects")]] [[Public]] ObjectsController {
public:
    [[GetRoute]]
    void getObject() {
    }
};
"#,
        },
        Self {
            extension: "cs",
            programs: &[("dotnet", "--version")],
            controller: r#"[RequestRoute("/objects")]
[Public]
class ObjectsController {
    [GetRoute]
    public void GetObject() {
    }
}
"#,
        },
        Self {
            extension: "fs",
            programs: &[("dotnet", "--version")],
            controller: r#"[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute>]
    member this.GetObject() : unit =
        ()
"#,
        },
        Self {
            extension: "js",
            programs: &[("node", "--version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
  /** @returns {void} */
  @GetRoute
  getObject() {
  }
}
"#,
        },
        Self {
            extension: "ts",
            programs: &[("node", "--version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
  @GetRoute
  getObject(): void {
  }
}
"#,
        },
        Self {
            extension: "kt",
            programs: &[("java", "-version"), ("kotlinc", "-version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    fun getObject(): Unit {
    }
}
"#,
        },
        Self {
            extension: "dart",
            programs: &[("dart", "--version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
  @GetRoute
  void getObject() {
  }
}
"#,
        },
        Self {
            extension: "php",
            programs: &[("php-cgi", "--version")],
            controller: r#"<?php
#[RequestRoute("/objects")]
#[Public]
class ObjectsController {
    #[GetRoute]
    public function getObject(): void {
    }
}
"#,
        },
        Self {
            extension: "rb",
            programs: &[("ruby", "--version")],
            controller: r#"#[RequestRoute("/objects")]
#[Public]
class ObjectsController
  # @return [void]
  #[GetRoute]
  def get_object
  end
end
"#,
        },
        Self {
            extension: "py",
            programs: &[("python3", "--version")],
            controller: r#"@request_route("/objects")
@public
class ObjectsController:
    @get_route
    def get_object(self) -> None:
        pass
"#,
        },
        Self {
            extension: "go",
            programs: &[("go", "version")],
            controller: r#"// @RequestRoute("/objects")
// @Public
type ObjectsController struct {
}

// @GetRoute
func (controller *ObjectsController) GetObject() error {
	return nil
}
"#,
        },
        Self {
            extension: "rs",
            programs: &[("cargo", "--version"), ("rustc", "--version")],
            controller: r#"#[RequestRoute("/objects")]
#[Public]
struct ObjectsController {}
impl ObjectsController {
    fn new() -> Self { Self {} }

    #[GetRoute]
    fn get_object(&self) {
    }
}
"#,
        },
        Self {
            extension: "lua",
            programs: &[("lua", "-v")],
            controller: r#"-- @RequestRoute("/objects")
-- @Public
---@class ObjectsController
ObjectsController = {}

---@return nil
-- @GetRoute
function ObjectsController:get_object()
end
"#,
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no void route language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} void routes: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }

    fn write_controller(&self, root: &Path) {
        VoidProject::write(root, self.extension, self.controller);
    }
}

struct VoidProject;

impl VoidProject {
    const GO_TWO_EMPTY_ROUTES: &'static str = r#"// @RequestRoute("/objects")
// @Public
type ObjectsController struct {
}

// @GetRoute
func (controller *ObjectsController) GetObject() error {
	return nil
}

// @GetRoute("/nothing")
func (controller *ObjectsController) GetNothing() {
}
"#;
    const GO_NATIVE_ANSWER_AND_ERROR: &'static str = r#"import (
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/objects")
// @Public
type ObjectsController struct {
}

// @GetRoute
func (controller *ObjectsController) GetObject() (*http.Response, error) {
	header := http.Header{"X-Bucket-Region": {"north-1"}}
	body := io.NopCloser(strings.NewReader("plain words"))
	return &http.Response{StatusCode: http.StatusOK, Header: header, Body: body}, nil
}
"#;
    const GO_NIL_MODEL_POINTER: &'static str = r#"// @RequestRoute("/objects")
// @Public
type ObjectsController struct {
}

// @GetRoute
func (controller *ObjectsController) GetObject() *Item {
	return nil
}
"#;
    const GO_ITEM_MODEL: &'static str = "type Item struct {\n\tName string `json:\"name\"`\n}\n";

    const WRITTEN_STATUSES: [(&'static str, &'static str); 3] = [
        (
            "ts",
            "@RequestRoute(\"/objects\")\n@Public\nclass ObjectsController {\n  @GetRoute\n  @ResponseStatus(202)\n  getObject(): void {\n  }\n\n  @GetRoute(\"/plain\")\n  @ResponseStatus(200)\n  getPlain(): void {\n  }\n}\n",
        ),
        (
            "java",
            "@RequestRoute(\"/objects\")\n@Public\nclass ObjectsController {\n    @GetRoute\n    @ResponseStatus(202)\n    void getObject() {\n    }\n\n    @GetRoute(\"/plain\")\n    @ResponseStatus(200)\n    void getPlain() {\n    }\n}\n",
        ),
        (
            "go",
            "// @RequestRoute(\"/objects\")\n// @Public\ntype ObjectsController struct {\n}\n\n// @GetRoute\n// @ResponseStatus(202)\nfunc (controller *ObjectsController) GetObject() error {\n\treturn nil\n}\n\n// @GetRoute(\"/plain\")\n// @ResponseStatus(200)\nfunc (controller *ObjectsController) GetPlain() error {\n\treturn nil\n}\n",
        ),
    ];

    fn write(root: &Path, extension: &str, controller: &str) {
        let folder = root.join("server/controllers");
        std::fs::create_dir_all(&folder).expect("controllers folder");
        let file = folder.join(format!("ObjectsController.{extension}"));
        std::fs::write(file, controller).expect("controller");
    }

    fn write_go_item_model(root: &Path) {
        let folder = root.join("server/models");
        std::fs::create_dir_all(&folder).expect("models folder");
        std::fs::write(folder.join("Item.go"), Self::GO_ITEM_MODEL).expect("model");
    }

    fn header_values<'answer>(head: &'answer str, name: &str) -> Vec<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
            .collect()
    }

    fn assert_no_content(answer: &str, label: &str) {
        Self::assert_empty(answer, "HTTP/1.1 204", label);
    }

    fn assert_empty(answer: &str, status_line: &str, label: &str) {
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with(status_line), "{label}: {answer}");
        assert_eq!(body, "", "{label}: {answer}");
        assert!(
            Self::header_values(head, "content-type").is_empty(),
            "{label}: {answer}"
        );
    }
}

async fn answers_no_content_in(extension: &str) {
    let language = VoidLanguage::named(extension);
    if !language.available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    language.write_controller(root.path());
    let answers = JsonHttp::get_all(root.path(), &["/objects"]).await;
    VoidProject::assert_no_content(&answers[0], extension);
}

one_test_per_case!(
    a_route_without_a_value_answers_no_content,
    async answers_no_content_in,
    all VoidLanguage::ALL.map(|language| language.extension),
    [
        java => "java",
        groovy => "groovy",
        cpp => "hpp",
        csharp => "cs",
        fsharp => "fs",
        javascript => "js",
        typescript => "ts",
        kotlin => "kt",
        dart => "dart",
        php => "php",
        ruby => "rb",
        python => "py",
        go => "go",
        rust => "rs",
        lua => "lua",
    ]
);

#[tokio::test]
async fn a_go_route_with_only_an_error_answers_no_content_without_a_body() {
    if !VoidLanguage::named("go").available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    VoidProject::write(root.path(), "go", VoidProject::GO_TWO_EMPTY_ROUTES);
    let answers = JsonHttp::get_all(root.path(), &["/objects", "/objects/nothing"]).await;
    VoidProject::assert_no_content(&answers[0], "/objects");
    VoidProject::assert_no_content(&answers[1], "/objects/nothing");
}

#[tokio::test]
async fn a_go_route_returning_a_native_answer_and_an_error_passes_it_through() {
    if !VoidLanguage::named("go").available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    VoidProject::write(root.path(), "go", VoidProject::GO_NATIVE_ANSWER_AND_ERROR);
    let answers = JsonHttp::get_all(root.path(), &["/objects"]).await;
    let answer = &answers[0];
    let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
    assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(
        VoidProject::header_values(head, "x-bucket-region"),
        ["north-1"],
        "{answer}"
    );
    assert_eq!(body, "plain words", "{answer}");
}

#[tokio::test]
async fn a_go_route_returning_a_nil_model_pointer_still_answers_null() {
    if !VoidLanguage::named("go").available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    VoidProject::write_go_item_model(root.path());
    VoidProject::write(root.path(), "go", VoidProject::GO_NIL_MODEL_POINTER);
    let answers = JsonHttp::get_all(root.path(), &["/objects"]).await;
    let answer = &answers[0];
    let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
    assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(body, "null", "{answer}");
}

async fn answers_its_written_status_in(wanted: &str) {
    let (extension, controller) = VoidProject::WRITTEN_STATUSES
        .into_iter()
        .find(|case| case.0 == wanted)
        .expect("a language with a written status");
    if !VoidLanguage::named(extension).available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    VoidProject::write(root.path(), extension, controller);
    let answers = JsonHttp::get_all(root.path(), &["/objects", "/objects/plain"]).await;
    VoidProject::assert_empty(&answers[0], "HTTP/1.1 202", extension);
    VoidProject::assert_empty(&answers[1], "HTTP/1.1 200", extension);
}

one_test_per_case!(
    a_route_without_a_value_answers_its_written_status,
    async answers_its_written_status_in,
    all VoidProject::WRITTEN_STATUSES.map(|case| case.0),
    [
        typescript => "ts",
        java => "java",
        go => "go",
    ]
);
