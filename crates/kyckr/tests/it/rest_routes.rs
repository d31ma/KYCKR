#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct RestProject {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    controller: &'static str,
    other_files: &'static [(&'static str, &'static str)],
}

impl RestProject {
    const TOO_LONG: &'static str = "may be at most 1024 bytes long";
    const DRIVE_LETTER: &'static str = "may not start with a drive letter such as 'C:'";
    const CONTROL: &'static str = "may not have a control character";
    const EMPTY_PART: &'static str = "may not have an empty part";
    const BACKSLASH: &'static str = "may not have a backslash";
    const ENCODED_SLASH: &'static str = "may not have an encoded slash";
    const DOT_PART: &'static str = "may not have a part that is '.' or '..'";
    const JAVASCRIPT: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: r#"@RequestRoute("/{bucket}")
@Public
class ObjectsController {
  /**
   * @param {string} bucket
   * @param {string} key
   * @returns {string}
   */
  @GetRoute("/{key...}")
  getObject(@FromPath bucket, @FromPath key) {
    return `${bucket}|${key}`
  }
}
"#,
        other_files: &[],
    };
    const PYTHON: Self = Self {
        extension: "py",
        programs: &[("python3", "--version")],
        controller: r#"from typing import Annotated


@request_route("/{bucket}")
@public
class ObjectsController:
    @get_route("/{key...}")
    def get_object(self, bucket: Annotated[str, from_path], key: Annotated[str, from_path]) -> str:
        return f"{bucket}|{key}"
"#,
        other_files: &[],
    };
    const GO: Self = Self {
        extension: "go",
        programs: &[("go", "version")],
        controller: r#"// @RequestRoute("/{bucket}")
// @Public
type ObjectsController struct {
}

// @GetRoute("/{key...}")
func (controller *ObjectsController) GetObject(
	// @FromPath
	bucket string,
	// @FromPath
	key string,
) string {
	return bucket + "|" + key
}
"#,
        other_files: &[],
    };
    const JAVA: Self = Self {
        extension: "java",
        programs: &[("java", "-version"), ("javac", "-version")],
        controller: r#"@RequestRoute("/{bucket}")
@Public
class ObjectsController {
    @GetRoute("/{key...}")
    String getObject(@FromPath String bucket, @FromPath String key) {
        return bucket + "|" + key;
    }
}
"#,
        other_files: &[],
    };
    const BESIDE_OTHER_ROUTES: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: r#"@RequestRoute("/files")
@Public
class ObjectsController {
  /** @returns {string} */
  @GetRoute("/new")
  getNew() {
    return 'exact'
  }

  /**
   * @param {string} id
   * @returns {string}
   */
  @GetRoute("/{id}")
  getOne(@FromPath id) {
    return `one|${id}`
  }

  /**
   * @param {string} path
   * @returns {string}
   */
  @GetRoute("/{path...}")
  getRest(@FromPath path) {
    return `rest|${path}`
  }
}
"#,
        other_files: &[],
    };
    const ONE_PART: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: r#"@RequestRoute("/items")
@Public
class ObjectsController {
  /**
   * @param {string} id
   * @returns {string}
   */
  @GetRoute("/{id}")
  getOne(@FromPath id) {
    return `one|${id}`
  }
}
"#,
        other_files: &[],
    };
    const SIGNED_IN: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: r#"@RequestRoute("/files")
@SignedIn
class ObjectsController {
  /**
   * @param {string} path
   * @returns {string}
   */
  @GetRoute("/{path...}")
  getRest(@FromPath path) {
    return `rest|${path}`
  }
}
"#,
        other_files: &[(
            "server/controllers/AppIdentityProvider.js",
            r#"@IdentityProvider
class AppIdentityProvider {
  identify(@FromHeader("x-test-user") user) {
    return { user, roles: [] }
  }
}
"#,
        )],
    };
    const OWN_REFUSAL: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: Self::JAVASCRIPT.controller,
        other_files: &[(
            "server/controllers/ObjectsErrorHandler.js",
            r"@ErrorHandler
class ObjectsErrorHandler {
  /** @param {RequestRejected} error */
  @HandlesError
  refused(error) {
    return { code: 'InvalidKey', name: error.field }
  }
}
",
        )],
    };
    const REST_IN_THE_MIDDLE: Self = Self {
        extension: "js",
        programs: &[("node", "--version")],
        controller: r#"@RequestRoute("/files")
@Public
class ObjectsController {
  /**
   * @param {string} path
   * @returns {string}
   */
  @GetRoute("/{path...}/details")
  getRest(@FromPath path) {
    return path
  }
}
"#,
        other_files: &[],
    };

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} rest routes: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }

    fn write(&self, root: &Path) {
        let folder = root.join("server/controllers");
        std::fs::create_dir_all(&folder).expect("controllers folder");
        let file = folder.join(format!("ObjectsController.{}", self.extension));
        std::fs::write(file, self.controller).expect("controller");
        for (relative, source) in self.other_files {
            std::fs::write(root.join(relative), source).expect("other file");
        }
    }

    async fn check(&self, path: &str, status: &str, body: &str) {
        if !self.available() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        self.write(root.path());
        let answers = JsonHttp::get_all(root.path(), &[path]).await;
        let answer = &answers[0];
        let (head, found) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(
            head.starts_with(&format!("HTTP/1.1 {status}")),
            "{path}: {answer}"
        );
        assert!(found.contains(body), "{path}: {answer}");
    }

    async fn check_value(&self, path: &str, value: &str) {
        self.check(path, "200 OK", value).await;
    }

    async fn check_refused(path: &str, reason: &str) {
        let body =
            format!(r#"{{"error":"The path value 'key' {reason}.","field":"key","part":"path"}}"#);
        Self::JAVASCRIPT.check(path, "400 Bad Request", &body).await;
    }

    async fn check_no_route(&self, path: &str) {
        self.check(path, "404 Not Found", "").await;
    }
}

#[tokio::test]
async fn a_javascript_handler_gets_the_rest_of_the_path() {
    RestProject::JAVASCRIPT
        .check_value("/photos/a/b/c.txt", "photos|a/b/c.txt")
        .await;
}

#[tokio::test]
async fn a_python_handler_gets_the_rest_of_the_path() {
    RestProject::PYTHON
        .check_value("/photos/a/b/c.txt", "photos|a/b/c.txt")
        .await;
}

#[tokio::test]
async fn a_go_handler_gets_the_rest_of_the_path() {
    RestProject::GO
        .check_value("/photos/a/b/c.txt", "photos|a/b/c.txt")
        .await;
}

#[tokio::test]
async fn a_java_handler_gets_the_rest_of_the_path() {
    RestProject::JAVA
        .check_value("/photos/a/b/c.txt", "photos|a/b/c.txt")
        .await;
}

#[tokio::test]
async fn the_last_slash_stays_in_the_value() {
    RestProject::JAVASCRIPT
        .check_value("/photos/summer/", "photos|summer/")
        .await;
}

#[tokio::test]
async fn the_value_is_decoded_once() {
    RestProject::JAVASCRIPT
        .check_value("/photos/%252e%252e/a%20b", "photos|%2e%2e/a b")
        .await;
}

#[tokio::test]
async fn an_exact_route_wins_over_a_rest_route() {
    RestProject::BESIDE_OTHER_ROUTES
        .check_value("/files/new", "exact")
        .await;
}

#[tokio::test]
async fn a_one_part_route_wins_over_a_rest_route() {
    RestProject::BESIDE_OTHER_ROUTES
        .check_value("/files/a", "one|a")
        .await;
}

#[tokio::test]
async fn a_rest_route_answers_what_the_other_routes_do_not() {
    RestProject::BESIDE_OTHER_ROUTES
        .check_value("/files/a/b", "rest|a/b")
        .await;
}

#[tokio::test]
async fn an_empty_rest_matches_no_route() {
    RestProject::BESIDE_OTHER_ROUTES
        .check_no_route("/files/")
        .await;
}

#[tokio::test]
async fn a_missing_rest_matches_no_route() {
    RestProject::BESIDE_OTHER_ROUTES
        .check_no_route("/files")
        .await;
}

#[tokio::test]
async fn two_dots_are_refused() {
    RestProject::check_refused("/photos/a/../b", RestProject::DOT_PART).await;
}

#[tokio::test]
async fn encoded_dots_are_refused() {
    RestProject::check_refused("/photos/a/%2e%2e/b", RestProject::DOT_PART).await;
}

#[tokio::test]
async fn one_dot_is_refused() {
    RestProject::check_refused("/photos/./b", RestProject::DOT_PART).await;
}

#[tokio::test]
async fn an_encoded_slash_is_refused() {
    RestProject::check_refused("/photos/a%2Fb", RestProject::ENCODED_SLASH).await;
}

#[tokio::test]
async fn an_encoded_backslash_is_refused() {
    RestProject::check_refused("/photos/a%5Cb", RestProject::BACKSLASH).await;
}

#[tokio::test]
async fn an_empty_part_is_refused() {
    RestProject::check_refused("/photos/a//b", RestProject::EMPTY_PART).await;
}

#[tokio::test]
async fn a_control_character_is_refused() {
    RestProject::check_refused("/photos/a%00b", RestProject::CONTROL).await;
}

#[tokio::test]
async fn a_drive_letter_is_refused_on_every_system() {
    RestProject::check_refused("/photos/C:/Windows", RestProject::DRIVE_LETTER).await;
}

#[tokio::test]
async fn an_encoded_drive_letter_is_refused_on_every_system() {
    RestProject::check_refused("/photos/c%3A/Windows", RestProject::DRIVE_LETTER).await;
}

#[tokio::test]
async fn a_value_over_the_size_limit_is_refused() {
    let path = format!("/photos/{}", "a".repeat(1_025));
    RestProject::check_refused(&path, RestProject::TOO_LONG).await;
}

#[tokio::test]
async fn a_one_part_value_of_two_dots_matches_no_route() {
    RestProject::ONE_PART.check_no_route("/items/..").await;
}

#[tokio::test]
async fn a_one_part_value_of_two_encoded_dots_matches_no_route() {
    RestProject::ONE_PART.check_no_route("/items/%2e%2e").await;
}

#[tokio::test]
async fn a_caller_who_is_not_signed_in_gets_401_before_the_value_is_read() {
    RestProject::SIGNED_IN
        .check("/files/a/../b", "401 Unauthorized", "")
        .await;
}

#[tokio::test]
async fn the_error_handler_of_the_application_shapes_the_refusal() {
    RestProject::OWN_REFUSAL
        .check(
            "/photos/a/../b",
            "400 Bad Request",
            r#"{"code":"InvalidKey","name":"key"}"#,
        )
        .await;
}

#[tokio::test]
async fn an_unsupported_verb_gets_405_for_a_refused_value() {
    if !RestProject::JAVASCRIPT.available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    RestProject::JAVASCRIPT.write(root.path());
    let request = String::from(
        "DELETE /photos/a/../b HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    let answers = JsonHttp::exchange_all(root.path(), &[request]).await;
    let answer = &answers[0];
    assert!(answer.starts_with("HTTP/1.1 405"), "{answer}");
}

#[test]
fn a_rest_variable_before_the_last_part_stops_the_build() {
    let root = tempfile::tempdir().expect("project");
    RestProject::REST_IN_THE_MIDDLE.write(root.path());
    let failure = BackendServer::discover(root.path()).expect_err("refused route path");
    let text = format!("{failure:?}");
    assert!(text.contains("must be the last part"), "{text}");
}
