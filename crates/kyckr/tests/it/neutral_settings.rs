#![allow(clippy::expect_used)]

use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{
    ApplicationConfig, HandlerCancellation, HandlerSource, HandlerSupervisor,
    HandlerSupervisorOptions,
};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::time::Duration;
use yckr_contracts::{HandlerRequest, HttpMethod};

struct NeutralSettings;

impl NeutralSettings {
    const SETTINGS: &str =
        r#"{"catalog":{"size":20,"rate":0.1,"label":"Caf\u00e9 \"one\": {a}"},"tags":["x","y"]}"#;

    const JAVASCRIPT: &str = r"
export class Handler {
  static GET() {
    const first = JSON.parse(process.env.KYCKR_APPLICATION_JSON)
    return { first, neutral: JSON.parse(process.env.APPLICATION_JSON) }
  }
}
";

    const PYTHON: &str = r#"
import json
import os


class Handler:
    @staticmethod
    def GET(request):
        first = json.loads(os.environ["KYCKR_APPLICATION_JSON"])
        return {"first": first, "neutral": json.loads(os.environ["APPLICATION_JSON"])}
"#;

    const RUBY: &str = r#"
class Handler
  def self.GET(request)
    first = JSON.parse(ENV.fetch("KYCKR_APPLICATION_JSON"))
    { "first" => first, "neutral" => JSON.parse(ENV.fetch("APPLICATION_JSON")) }
  end
end
"#;

    const PHP: &str = r#"<?php
class Handler {
    public static function GET(): void {
        header('Content-Type: application/json');
        echo '{"first":' . getenv('KYCKR_APPLICATION_JSON') . ',"neutral":' . getenv('APPLICATION_JSON') . '}';
    }
}
"#;

    const JAVA: &str = r#"
class Handler {
    static void GET(com.sun.net.httpserver.HttpExchange exchange) throws java.io.IOException {
        String text = "{\"first\":" + System.getenv("KYCKR_APPLICATION_JSON") + ",\"neutral\":" + System.getenv("APPLICATION_JSON") + "}";
        byte[] body = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        exchange.getResponseHeaders().add("content-type", "application/json");
        exchange.sendResponseHeaders(200, body.length);
        exchange.getResponseBody().write(body);
    }
}
"#;

    const KOTLIN: &str = r#"
object Handler {
    @JvmStatic fun GET(exchange: com.sun.net.httpserver.HttpExchange) {
        val text = "{\"first\":" + System.getenv("KYCKR_APPLICATION_JSON") + ",\"neutral\":" + System.getenv("APPLICATION_JSON") + "}"
        val body = text.toByteArray()
        exchange.responseHeaders.add("content-type", "application/json")
        exchange.sendResponseHeaders(200, body.size.toLong())
        exchange.responseBody.write(body)
    }
}
"#;

    const CSHARP: &str = r#"
class Handler {
    public static HttpResponseMessage GET(HttpRequestMessage request) {
        var first = System.Environment.GetEnvironmentVariable("KYCKR_APPLICATION_JSON");
        var neutral = System.Environment.GetEnvironmentVariable("APPLICATION_JSON");
        var text = "{\"first\":" + first + ",\"neutral\":" + neutral + "}";
        return new HttpResponseMessage(System.Net.HttpStatusCode.OK) { Content = new StringContent(text, System.Text.Encoding.UTF8, "application/json") };
    }
}
"#;

    const FSHARP: &str = r#"open System.Net.Http

type Handler =
    static member GET(request: HttpRequestMessage) : HttpResponseMessage =
        let first = System.Environment.GetEnvironmentVariable("KYCKR_APPLICATION_JSON")
        let neutral = System.Environment.GetEnvironmentVariable("APPLICATION_JSON")
        let text = "{\"first\":" + first + ",\"neutral\":" + neutral + "}"
        let response = new HttpResponseMessage(System.Net.HttpStatusCode.OK)
        response.Content <- new StringContent(text, System.Text.Encoding.UTF8, "application/json")
        response
"#;

    const RUST: &str = r#"
struct Handler;
impl Handler {
    fn GET() -> http::Response<Vec<u8>> {
        let first = std::env::var("KYCKR_APPLICATION_JSON").expect("first settings");
        let neutral = std::env::var("APPLICATION_JSON").expect("neutral settings");
        http::Response::builder()
            .header("content-type", "application/json")
            .body(format!("{{\"first\":{first},\"neutral\":{neutral}}}").into_bytes())
            .unwrap_or_default()
    }
}
"#;

    const GO: &str = r#"
import (
	"io"
	"net/http"
	"os"
	"strings"
)

type Handler struct{}

func (Handler) GET(request *http.Request) *http.Response {
	body := `{"first":` + os.Getenv("KYCKR_APPLICATION_JSON") + `,"neutral":` + os.Getenv("APPLICATION_JSON") + `}`
	return &http.Response{
		StatusCode: http.StatusOK,
		Header:     http.Header{"Content-Type": {"application/json"}},
		Body:       io.NopCloser(strings.NewReader(body)),
	}
}
"#;

    const DART: &str = r#"import 'dart:io';
import 'package:shelf/shelf.dart';

class Handler {
  Response GET(Request request) {
    final first = Platform.environment['KYCKR_APPLICATION_JSON'];
    final neutral = Platform.environment['APPLICATION_JSON'];
    final text = '{"first":$first,"neutral":$neutral}';
    return Response.ok(text, headers: {'content-type': 'application/json'});
  }
}
"#;

    const LUA: &str = r#"---@class Handler
Handler = {}

---@param request table
---@return table
function Handler.GET(request)
  local first = YonJson.decode(os.getenv("KYCKR_APPLICATION_JSON"))
  return { first = first, neutral = YonJson.decode(os.getenv("APPLICATION_JSON")) }
end
"#;

    const CPP: &str = r#"#pragma once
#include <cstdlib>
#include <string>

class [[RequestRoute("/settings")]] [[Public]] SettingsController {
public:
    [[GetRoute]]
    yckr::http::HttpResponseMessage getSettings() {
        yckr::json::JsonNode application = yckr::yon::YonApplication::snapshot();
        bool found = application.count() == 1;
        bool withheld = std::getenv("APPLICATION_JSON") == nullptr;
        yckr::http::HttpResponseMessage response;
        response.content = yckr::http::HttpContent(std::string("{\"found\":") + (found ? "true" : "false") + ",\"withheld\":" + (withheld ? "true" : "false") + "}");
        return response;
    }
};
"#;

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
    }

    fn supervisor(root: &Path, extension: &str) -> HandlerSupervisor {
        let mut options = HandlerSupervisorOptions {
            default_timeout: Duration::from_mins(2),
            application: ApplicationConfig::load(root).expect("settings"),
            ..HandlerSupervisorOptions::default()
        };
        if extension == "ts" {
            options.runtimes.javascript = "bun".into();
        }
        HandlerSupervisor::new(options).expect("supervisor")
    }

    async fn answer(relative: &str, handler: &str) -> Value {
        let root = tempfile::tempdir().expect("project");
        Self::write(root.path(), "server/application.json", Self::SETTINGS);
        Self::write(root.path(), relative, handler);
        let source = HandlerSource::discover(root.path(), relative).expect("handler");
        let extension = relative.rsplit('.').next().expect("extension");
        let response = Self::supervisor(root.path(), extension)
            .invoke(
                &source,
                &HandlerRequest::route("neutral_settings", "/settings", HttpMethod::Get),
                &HandlerCancellation::default(),
            )
            .await
            .expect("answer");
        assert_eq!(response.status, 200, "{extension}: {response:?}");
        serde_json::from_str(&response.body.expect("body").data).expect("JSON")
    }

    fn available(program: &str, flag: &str) -> bool {
        Toolchain::checked(program, ProgramProbe::answers(program, flag))
    }

    async fn assert_both_names(extension: &str, handler: &str) {
        let relative = format!("server/workers/settings.{extension}");
        let seen = Self::answer(&relative, handler).await;
        let written: Value = serde_json::from_str(Self::SETTINGS).expect("settings");
        let first = seen["first"].as_object().expect("first name");
        assert_eq!(first.len(), 1, "{extension}: one root key");
        assert_eq!(first.values().next(), Some(&written), "{extension}");
        assert_eq!(seen["neutral"], written, "{extension}");
    }

    async fn assert_when_installed(program: &str, flag: &str, extension: &str, handler: &str) {
        if Self::available(program, flag) {
            Self::assert_both_names(extension, handler).await;
        }
    }
}

#[tokio::test]
async fn javascript_reads_its_settings_under_the_neutral_name() {
    NeutralSettings::assert_both_names("js", NeutralSettings::JAVASCRIPT).await;
}

#[tokio::test]
async fn typescript_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::JAVASCRIPT;
    NeutralSettings::assert_when_installed("bun", "--version", "ts", handler).await;
}

#[tokio::test]
async fn python_reads_its_settings_under_the_neutral_name() {
    NeutralSettings::assert_both_names("py", NeutralSettings::PYTHON).await;
}

#[tokio::test]
async fn ruby_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::RUBY;
    NeutralSettings::assert_when_installed("ruby", "--version", "rb", handler).await;
}

#[tokio::test]
async fn php_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::PHP;
    NeutralSettings::assert_when_installed("php-cgi", "--version", "php", handler).await;
}

#[tokio::test]
async fn java_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::JAVA;
    NeutralSettings::assert_when_installed("java", "--version", "java", handler).await;
}

#[tokio::test]
async fn groovy_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::JAVA;
    NeutralSettings::assert_when_installed("groovyc", "--version", "groovy", handler).await;
}

#[tokio::test]
async fn kotlin_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::KOTLIN;
    NeutralSettings::assert_when_installed("kotlinc", "-version", "kt", handler).await;
}

#[tokio::test]
async fn csharp_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::CSHARP;
    NeutralSettings::assert_when_installed("dotnet", "--version", "cs", handler).await;
}

#[tokio::test]
async fn fsharp_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::FSHARP;
    NeutralSettings::assert_when_installed("dotnet", "--version", "fs", handler).await;
}

#[tokio::test]
async fn rust_reads_its_settings_under_the_neutral_name() {
    NeutralSettings::assert_both_names("rs", NeutralSettings::RUST).await;
}

#[tokio::test]
async fn go_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::GO;
    NeutralSettings::assert_when_installed("go", "version", "go", handler).await;
}

#[tokio::test]
async fn dart_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::DART;
    NeutralSettings::assert_when_installed("dart", "--version", "dart", handler).await;
}

#[tokio::test]
async fn lua_reads_its_settings_under_the_neutral_name() {
    let handler = NeutralSettings::LUA;
    NeutralSettings::assert_when_installed("lua", "-v", "lua", handler).await;
}

#[tokio::test]
async fn cpp_reads_its_settings_through_the_snapshot_and_gets_no_neutral_name() {
    if !NeutralSettings::available("clang++", "--version") {
        return;
    }
    let relative = "server/controllers/SettingsController.hpp";
    let seen = NeutralSettings::answer(relative, NeutralSettings::CPP).await;
    assert_eq!(seen, serde_json::json!({"found": true, "withheld": true}));
}
