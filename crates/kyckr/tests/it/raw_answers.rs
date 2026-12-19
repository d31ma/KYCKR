#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct RawLanguage {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    controller: &'static str,
}

impl RawLanguage {
    const ALL: [Self; 15] = [
        Self {
            extension: "java",
            programs: &[("java", "-version"), ("javac", "-version")],
            controller: r#"import com.sun.net.httpserver.HttpExchange;
import java.nio.charset.StandardCharsets;

@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    void getObject(HttpExchange exchange) throws java.io.IOException {
        byte[] body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>".getBytes(StandardCharsets.UTF_8);
        exchange.getResponseHeaders().add("content-type", "application/xml");
        exchange.getResponseHeaders().add("x-bucket-region", "north-1");
        exchange.sendResponseHeaders(404, body.length);
        exchange.getResponseBody().write(body);
    }
}
"#,
        },
        Self {
            extension: "groovy",
            programs: &[("java", "-version"), ("groovyc", "--version")],
            controller: r#"import com.sun.net.httpserver.HttpExchange
import java.nio.charset.StandardCharsets

@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    void getObject(HttpExchange exchange) throws java.io.IOException {
        byte[] body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>".getBytes(StandardCharsets.UTF_8)
        exchange.getResponseHeaders().add("content-type", "application/xml")
        exchange.getResponseHeaders().add("x-bucket-region", "north-1")
        exchange.sendResponseHeaders(404, body.length)
        exchange.getResponseBody().write(body)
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
    tachyon::http::HttpResponseMessage getObject() {
        tachyon::http::HttpResponseMessage response;
        response.statusCode = tachyon::http::HttpStatusCode::NotFound;
        response.headers.add("content-type", "application/xml");
        response.headers.add("x-bucket-region", "north-1");
        response.content = tachyon::http::StringContent("<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>");
        return response;
    }
};
"#,
        },
        Self {
            extension: "cs",
            programs: &[("dotnet", "--version")],
            controller: r#"using System.Net;
using System.Net.Http;
using System.Text;

[RequestRoute("/objects")]
[Public]
class ObjectsController {
    [GetRoute]
    public HttpResponseMessage GetObject() {
        var body = new StringContent("<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>", Encoding.UTF8, "application/xml");
        var response = new HttpResponseMessage(HttpStatusCode.NotFound) { Content = body };
        response.Headers.Add("x-bucket-region", "north-1");
        return response;
    }
}
"#,
        },
        Self {
            extension: "fs",
            programs: &[("dotnet", "--version")],
            controller: r#"open System.Net
open System.Net.Http
open System.Text

[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute>]
    member this.GetObject() : HttpResponseMessage =
        let body = new StringContent("<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>", Encoding.UTF8, "application/xml")
        let response = new HttpResponseMessage(HttpStatusCode.NotFound, Content = body)
        response.Headers.Add("x-bucket-region", "north-1")
        response
"#,
        },
        Self {
            extension: "js",
            programs: &[("node", "--version")],
            controller: r#"@RequestRoute("/objects")
@Public
class ObjectsController {
  /** @returns {Response} */
  @GetRoute
  getObject() {
    const body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>"
    return new Response(body, {
      status: 404,
      headers: { 'content-type': 'application/xml', 'x-bucket-region': 'north-1' },
    })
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
  getObject(): Response {
    const body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>"
    return new Response(body, {
      status: 404,
      headers: { 'content-type': 'application/xml', 'x-bucket-region': 'north-1' },
    })
  }
}
"#,
        },
        Self {
            extension: "kt",
            programs: &[("java", "-version"), ("kotlinc", "-version")],
            controller: r#"import com.sun.net.httpserver.HttpExchange

@RequestRoute("/objects")
@Public
class ObjectsController {
    @GetRoute
    fun getObject(exchange: HttpExchange) {
        val body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>".toByteArray()
        exchange.responseHeaders.add("content-type", "application/xml")
        exchange.responseHeaders.add("x-bucket-region", "north-1")
        exchange.sendResponseHeaders(404, body.size.toLong())
        exchange.responseBody.write(body)
    }
}
"#,
        },
        Self {
            extension: "dart",
            programs: &[("dart", "--version")],
            controller: r#"import 'package:shelf/shelf.dart';

@RequestRoute("/objects")
@Public
class ObjectsController {
  @GetRoute
  Response getObject() => Response(
        404,
        body: "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>",
        headers: {'content-type': 'application/xml', 'x-bucket-region': 'north-1'},
      );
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
        http_response_code(404);
        header('Content-Type: application/xml');
        header('X-Bucket-Region: north-1');
        echo "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>";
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
  # @return [Array]
  #[GetRoute]
  def get_object
    headers = { "content-type" => "application/xml", "x-bucket-region" => "north-1" }
    body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>"
    [404, headers, [body]]
  end
end
"#,
        },
        Self {
            extension: "py",
            programs: &[("python3", "--version")],
            controller: r#"from http import HTTPStatus


@request_route("/objects")
@public
class ObjectsController:
    @get_route
    def get_object(self) -> tuple[HTTPStatus, dict[str, str], str]:
        headers = {"content-type": "application/xml", "x-bucket-region": "north-1"}
        body = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>"
        return (HTTPStatus.NOT_FOUND, headers, body)
"#,
        },
        Self {
            extension: "go",
            programs: &[("go", "version")],
            controller: r#"import (
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/objects")
// @Public
type ObjectsController struct {
}

// @GetRoute
func (controller *ObjectsController) GetObject() *http.Response {
	header := http.Header{"Content-Type": {"application/xml"}, "X-Bucket-Region": {"north-1"}}
	body := io.NopCloser(strings.NewReader("<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>"))
	return &http.Response{StatusCode: http.StatusNotFound, Header: header, Body: body}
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
    fn get_object(&self) -> http::Response<Vec<u8>> {
        http::Response::builder()
            .status(404)
            .header("content-type", "application/xml")
            .header("x-bucket-region", "north-1")
            .body(b"<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>".to_vec())
            .unwrap_or_default()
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

---@return table
-- @GetRoute
function ObjectsController:get_object()
  local headers = { ["content-type"] = "application/xml", ["x-bucket-region"] = "north-1" }
  return { 404, headers, "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>" }
end
"#,
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no raw answer language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} raw answers: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }

    fn write_controller(&self, root: &Path) {
        RawProject::write(root, self.extension, self.controller);
    }
}

struct RawProject;

impl RawProject {
    const XML: &'static str = "<?xml version='1.0' encoding='UTF-8'?>\n<Error><Code>NoSuchKey</Code><Message>No key \"a &amp; b\"</Message></Error>";
    const ECHO_CONTROLLER: &'static str = r#"@RequestRoute("/objects")
@Public
class ObjectsController {
  /**
   * @param {Request} request
   * @returns {Promise<Response>}
   */
  @PostRoute
  async postObject(request) {
    const text = await request.text()
    return new Response(text, {
      headers: { 'x-sent-type': request.headers.get('content-type') },
    })
  }
}
"#;

    fn write(root: &Path, extension: &str, controller: &str) {
        let folder = root.join("server/controllers");
        std::fs::create_dir_all(&folder).expect("controllers folder");
        let file = folder.join(format!("ObjectsController.{extension}"));
        std::fs::write(file, controller).expect("controller");
    }

    fn xml_request(body: &str) -> String {
        let length = body.len();
        format!(
            "POST /objects HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/xml\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
    }

    fn header_values<'answer>(head: &'answer str, name: &str) -> Vec<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
            .collect()
    }
}

async fn answers_exact_xml_in(extension: &str) {
    let language = RawLanguage::named(extension);
    if !language.available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    language.write_controller(root.path());
    let answers = JsonHttp::get_all(root.path(), &["/objects"]).await;
    let answer = &answers[0];
    let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
    assert!(
        head.starts_with("HTTP/1.1 404 Not Found"),
        "{extension}: {answer}"
    );
    let types = RawProject::header_values(head, "content-type");
    assert_eq!(types.len(), 1, "{extension}: {answer}");
    assert_eq!(
        types[0].split(';').next(),
        Some("application/xml"),
        "{extension}: {answer}"
    );
    assert_eq!(
        RawProject::header_values(head, "x-bucket-region"),
        ["north-1"],
        "{extension}: {answer}"
    );
    assert_eq!(body, RawProject::XML, "{extension}: {answer}");
}

one_test_per_case!(
    a_handler_answers_exact_xml_with_its_own_status_and_header,
    async answers_exact_xml_in,
    all RawLanguage::ALL.map(|language| language.extension),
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
async fn the_raw_request_text_reaches_the_handler() {
    if !RawLanguage::named("js").available() {
        return;
    }
    let sent = "<Tagging>\r\n  <Tag>caf\u{e9} &amp; \"tea\"</Tag>\n</Tagging>\n";
    let root = tempfile::tempdir().expect("project");
    RawProject::write(root.path(), "js", RawProject::ECHO_CONTROLLER);
    let requests = [RawProject::xml_request(sent)];
    let answers = JsonHttp::exchange_all(root.path(), &requests).await;
    let answer = &answers[0];
    let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
    assert!(head.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert_eq!(
        RawProject::header_values(head, "x-sent-type"),
        ["application/xml"],
        "{answer}"
    );
    assert_eq!(body, sent, "{answer}");
}
