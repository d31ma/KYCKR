use crate::handler_project::{HandlerProject, HandlerResult};
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::protocol_handler::ProtocolHandler;
use std::error::Error;
use std::process::Output;

struct HandlerCommands;

impl HandlerCommands {
    const PROTOCOL_PATH: &'static str = "server/workers/protocol.js";
    const PROTOCOL: &'static str = "export class Handler { static GET() { return { ok: true } } }";
    const SLOW: &'static str = r"
export class Handler {
  static async GET() {
    await new Promise((resolve) => setTimeout(resolve, 5000))
    return { tooLate: true }
  }
}
";
    const METHODS: &'static str = r"
export class Handler {
  static DELETE(request) { return request.method }
  static GET(request) { return request.method }
  static HEAD(request) { return request.method }
  static OPTIONS(request) { return request.method }
  static PATCH(request) { return request.method }
  static POST(request) { return request.method }
  static PUT(request) { return request.method }
}
";
    const STREAM: &'static str =
        "export class Handler {\n  static *GET() { yield {ready:true}; }\n}";
    const ALL_METHODS: [&'static str; 7] =
        ["DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT"];
    const INVALID_HEADERS: [&'static str; 2] = ["missing-equals", "=empty"];
    const KYCKR_VARIABLES: [&'static str; 3] = ["YON_SECRET", "HTTPS_PROXY", "APPLICATION_JSON"];
    const VARIABLE_CANARY: &'static str = "kyckr-variable-canary-4417";
    const RUNTIME_CANARY: &'static str = "runtime-does-not-exist-secret-canary";
    const RUBY_RUNTIME_CANARY: &'static str = "ruby-does-not-exist-secret-canary";
    const MISSING_RUNTIME: &'static str = "KY2112";
    const MISSING_RUNTIME_ERROR: &'static str = "error[KY2112]";
    const OPTION_REFUSED: &'static str = "KY2006";
    const USAGE_EXIT: i32 = 2;
    const STREAM_HINT: &'static str =
        "Use yckr --kw --k preview or yckr --kw --k start and request this method over HTTP/SSE.";

    fn project(contents: &str) -> Result<HandlerProject, Box<dyn Error>> {
        let project = HandlerProject::new()?;
        project.write(Self::PROTOCOL_PATH, contents)?;
        Ok(project)
    }

    fn invoked(project: &HandlerProject, arguments: &[&str]) -> Result<Output, Box<dyn Error>> {
        HandlerProject::output(project.invoke(Self::PROTOCOL_PATH).args(arguments))
    }

    fn assert_method_reaches(method: &str) -> HandlerResult {
        let project = Self::project(Self::METHODS)?;
        let output = Self::invoked(&project, &["--method", method])?;
        assert_eq!(HandlerProject::body(&output)?, method, "{method}");
        Ok(())
    }

    fn assert_header_is_a_usage_error(header: &str) -> HandlerResult {
        let project = Self::project(Self::PROTOCOL)?;
        let output = Self::invoked(&project, &["--header", header])?;
        assert_eq!(
            output.status.code(),
            Some(Self::USAGE_EXIT),
            "{header}: {}",
            HandlerProject::text(&output.stderr)
        );
        Ok(())
    }

    fn assert_variable_refused(name: &str) -> HandlerResult {
        let project = Self::project(Self::PROTOCOL)?;
        let output = HandlerProject::output(
            project
                .invoke(Self::PROTOCOL_PATH)
                .args(["--allow-env", name])
                .env(name, Self::VARIABLE_CANARY),
        )?;
        let message = HandlerProject::text(&output.stderr);
        assert!(!output.status.success(), "{name}");
        assert!(message.contains(Self::OPTION_REFUSED), "{name}: {message}");
        assert!(
            message.contains("is one of kyckr's own variables"),
            "{name}: {message}"
        );
        assert!(
            !message.contains(Self::VARIABLE_CANARY),
            "{name}: {message}"
        );
        assert!(
            !HandlerProject::text(&output.stdout).contains(Self::VARIABLE_CANARY),
            "{name}"
        );
        Ok(())
    }

    fn assert_runtime_diagnostics(project: &HandlerProject) -> HandlerResult {
        let human = Self::invoked(project, &["--javascript-runtime", Self::RUNTIME_CANARY])?;
        let text = HandlerProject::text(&human.stderr);
        assert!(!human.status.success(), "{text}");
        assert!(text.contains(Self::MISSING_RUNTIME_ERROR), "{text}");
        assert!(!text.contains(Self::RUNTIME_CANARY), "{text}");
        let machine = HandlerProject::output(
            project
                .invoke_with_json_diagnostics(Self::PROTOCOL_PATH)
                .args(["--javascript-runtime", Self::RUNTIME_CANARY]),
        )?;
        assert!(!machine.status.success());
        let report: serde_json::Value = serde_json::from_slice(&machine.stderr)?;
        assert_eq!(report["diagnostics"][0]["code"], Self::MISSING_RUNTIME);
        assert!(!HandlerProject::text(&machine.stderr).contains(Self::RUNTIME_CANARY));
        Ok(())
    }

    fn assert_source_escape_diagnostic(project: &HandlerProject) -> HandlerResult {
        let machine =
            HandlerProject::output(&mut project.invoke_with_json_diagnostics("../yon.js"))?;
        assert!(!machine.status.success());
        let report: serde_json::Value = serde_json::from_slice(&machine.stderr)?;
        assert_eq!(report["contract_version"], 2, "{report}");
        assert_eq!(report["diagnostics"][0]["code"], "YC2002", "{report}");
        Ok(())
    }
}

fn answers_through_the_shared_contract(language: &str) {
    ProtocolHandler::named(language)
        .assert_answers()
        .unwrap_or_else(|error| panic!("{language}: {error}"));
}

fn the_method_reaches_the_handler(method: &str) {
    HandlerCommands::assert_method_reaches(method).unwrap_or_else(|error| panic!("{error}"));
}

fn the_header_is_a_usage_error(header: &str) {
    HandlerCommands::assert_header_is_a_usage_error(header)
        .unwrap_or_else(|error| panic!("{error}"));
}

fn the_variable_is_refused(name: &str) {
    HandlerCommands::assert_variable_refused(name).unwrap_or_else(|error| panic!("{error}"));
}

one_test_per_case!(
    kyckr_invokes_a_handler_through_the_shared_contract,
    answers_through_the_shared_contract,
    all ProtocolHandler::INTERPRETED.map(|handler| handler.language),
    [
        javascript => "javascript",
        python => "python",
    ]
);

one_test_per_case!(
    every_protocol_http_method_reaches_the_handler,
    the_method_reaches_the_handler,
    all HandlerCommands::ALL_METHODS,
    [
        delete => "DELETE",
        get => "GET",
        head => "HEAD",
        options => "OPTIONS",
        patch => "PATCH",
        post => "POST",
        put => "PUT",
    ]
);

one_test_per_case!(
    an_invalid_header_is_a_usage_error,
    the_header_is_a_usage_error,
    all HandlerCommands::INVALID_HEADERS,
    [
        a_header_without_equals => "missing-equals",
        a_header_without_a_name => "=empty",
    ]
);

one_test_per_case!(
    the_allow_env_option_refuses_kyckr_own_variables,
    the_variable_is_refused,
    all HandlerCommands::KYCKR_VARIABLES,
    [
        a_yon_name => "YON_SECRET",
        a_proxy_name => "HTTPS_PROXY",
        the_settings_name => "APPLICATION_JSON",
    ]
);

#[test]
fn a_missing_ruby_runtime_is_refused_without_its_name() -> HandlerResult {
    let project = ProtocolHandler::RUBY.project()?;
    let output = HandlerProject::output(
        project
            .invoke(ProtocolHandler::RUBY.source)
            .args(["--ruby-runtime", HandlerCommands::RUBY_RUNTIME_CANARY]),
    )?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains(HandlerCommands::MISSING_RUNTIME_ERROR),
        "{stderr}"
    );
    assert!(!stderr.contains("secret-canary"), "{stderr}");
    Ok(())
}

#[test]
fn kyckr_invokes_a_ruby_handler_through_the_shared_contract() -> HandlerResult {
    if !HandlerToolchain::checked_on_unix(ProtocolHandler::RUBY_PROGRAM, "--version") {
        return Ok(());
    }
    ProtocolHandler::RUBY.assert_answers()
}

#[test]
fn handler_error_responses_and_supervisor_diagnostics_remain_distinct() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::PROTOCOL)?;
    let method = HandlerCommands::invoked(&project, &["--method", "DELETE"])?;
    let response = HandlerProject::response(&method)?;
    assert_eq!(response["status"], 405, "{response}");
    assert_eq!(response["error"]["code"], "KY2202", "{response}");
    HandlerCommands::assert_runtime_diagnostics(&project)?;
    HandlerCommands::assert_source_escape_diagnostic(&project)
}

#[test]
fn a_handler_past_its_deadline_is_stopped_with_the_deadline_failure() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::SLOW)?;
    let output = HandlerCommands::invoked(&project, &["--timeout-ms", "40"])?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("KY2110"), "{stderr}");
    Ok(())
}

#[test]
fn an_invalid_environment_name_is_refused() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::PROTOCOL)?;
    let output = HandlerCommands::invoked(&project, &["--allow-env", "BAD-NAME"])?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains(HandlerCommands::OPTION_REFUSED), "{stderr}");
    Ok(())
}

#[test]
#[cfg(not(windows))]
fn a_partial_isolation_policy_fails_closed() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::PROTOCOL)?;
    project.write(
        "server/application.json",
        r#"{"handlers":{"isolation":{"mode":"firecracker"}}}"#,
    )?;
    let output = HandlerProject::output(&mut project.invoke(HandlerCommands::PROTOCOL_PATH))?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("KY2010"), "{stderr}");
    assert!(
        stderr.contains("handlers.isolation.firecracker.driver"),
        "{stderr}"
    );
    assert!(!output.stdout.windows(2).any(|bytes| bytes == b"ok"));
    Ok(())
}

#[test]
fn the_old_isolation_variable_has_no_effect() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::PROTOCOL)?;
    let old_name = ["YON", "ISOLATION"].join("_");
    let output = HandlerProject::output(
        project
            .invoke(HandlerCommands::PROTOCOL_PATH)
            .env(old_name, "container"),
    )?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    Ok(())
}

#[test]
fn a_single_response_invocation_refuses_a_stream_with_a_hint() -> HandlerResult {
    let project = HandlerCommands::project(HandlerCommands::STREAM)?;
    let output = HandlerCommands::invoked(&project, &[])?;
    let stderr = HandlerProject::text(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains(HandlerCommands::OPTION_REFUSED), "{stderr}");
    assert!(stderr.contains(HandlerCommands::STREAM_HINT), "{stderr}");
    assert!(
        output.stdout.is_empty(),
        "must not silently emit only the first frame"
    );
    Ok(())
}
