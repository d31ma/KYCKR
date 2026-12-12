use crate::handler_project::{HandlerProject, HandlerResult};
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::process::Command;

pub(crate) struct BackendDoctor;

impl BackendDoctor {
    pub(crate) const JAVASCRIPT_RUNTIME: &'static str = "YON_JAVASCRIPT_RUNTIME";
    const DOCTOR: &'static str = "doctor";
    const JSON: &'static str = "--json";
    const TOOLCHAINS: &'static str = "toolchains";
    const COMMAND: &'static str = "command";
    const REQUIREMENT: &'static str = "requirement";
    const INSTALL: &'static str = "install";
    const STATE: &'static str = "state";
    const MISSING: &'static str = "missing";
    const NO_TOOLCHAIN: &'static str = "no external toolchain";
    const CANARY: &'static str = "/private/credentials/doctor-runtime-canary";
    const JAVA: &'static str = "java";
    const BUN: &'static str = "bun";
    const DOTNET: &'static str = "dotnet";
    const PAGE_ONLY: [(&'static str, &'static str); 1] =
        [("client/pages/tac.html", "<main>x</main>")];
    const PYTHON_AND_JAVA: [(&'static str, &'static str); 2] = [
        ("server/controllers/AController.py", "source"),
        ("server/controllers/BController.java", "source"),
    ];
    const JAVASCRIPT_CONTROLLER: [(&'static str, &'static str); 1] = [(
        "server/controllers/ExampleController.js",
        "export class Handler {}",
    )];
    const FSHARP_AND_CSHARP: [(&'static str, &'static str); 2] = [
        ("server/controllers/AController.fs", "source"),
        ("server/controllers/BController.cs", "source"),
    ];
    const GO_FILES: [(&'static str, &'static str); 4] = [
        ("server/controllers/AController.go", "source"),
        ("middleware.go", "source"),
        ("server/workers/cleanup.go", "source"),
        (
            ".tachyonrc",
            r#"{"workers":{"server/workers/cleanup.go":{"every_seconds":60}}}"#,
        ),
    ];
    const GO_ENTRY: (&'static str, &'static str, &'static str) = (
        "go",
        "Yon Go compiler 'go'",
        "Install Go 1.27 or newer before starting Tachyon.",
    );
    const DART_FILES: [(&'static str, &'static str); 5] = [
        ("server/controllers/AController.dart", "source"),
        ("server/controllers/BController.dart", "source"),
        ("middleware.dart", "source"),
        ("server/workers/cleanup.dart", "source"),
        (
            ".tachyonrc",
            r#"{"workers":{"server/workers/cleanup.dart":{"every_seconds":60}}}"#,
        ),
    ];
    const DART_ENTRY: (&'static str, &'static str, &'static str) = (
        "dart",
        "Yon Dart compiler 'dart'",
        "Install the Dart SDK before starting Tachyon.",
    );
    const RUBY_FILES: [(&'static str, &'static str); 4] = [
        ("server/controllers/AController.rb", "source"),
        ("middleware.rb", "source"),
        ("server/workers/cleanup.rb", "source"),
        (
            ".tachyonrc",
            r#"{"workers":{"server/workers/cleanup.rb":{"every_seconds":60}}}"#,
        ),
    ];
    const RUBY_ENTRY: (&'static str, &'static str, &'static str) = (
        "ruby",
        "Yon Ruby runtime 'ruby'",
        "Install Ruby 3.3 or newer, or correct YON_RUBY_RUNTIME.",
    );
    const LUA_FILES: [(&'static str, &'static str); 2] = [
        ("server/controllers/AController.lua", "source"),
        ("middleware.lua", "source"),
    ];
    const LUA_ENTRY: (&'static str, &'static str, &'static str) = (
        "lua",
        "Yon Lua runtime 'lua'",
        "Install Lua 5.4 or newer and put its `lua` program on PATH before starting Tachyon.",
    );

    pub(crate) fn project(files: &[(&str, &str)]) -> Result<HandlerProject, Box<dyn Error>> {
        let project = HandlerProject::new()?;
        for (relative, contents) in files {
            project.write(relative, contents)?;
        }
        Ok(project)
    }

    pub(crate) fn command(project: &HandlerProject) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command.arg(Self::DOCTOR).arg(project.root());
        command
    }

    pub(crate) fn json_text(command: &mut Command) -> Result<String, Box<dyn Error>> {
        let output = command.arg(Self::JSON).output()?;
        Ok(HandlerProject::text(&output.stdout))
    }

    pub(crate) fn report(command: &mut Command) -> Result<serde_json::Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&Self::json_text(command)?)?)
    }

    pub(crate) fn human(command: &mut Command) -> Result<(bool, String), Box<dyn Error>> {
        let output = command.output()?;
        Ok((
            output.status.success(),
            HandlerProject::text(&output.stdout),
        ))
    }

    pub(crate) fn commands(report: &serde_json::Value) -> Vec<String> {
        Self::entries(report)
            .iter()
            .filter_map(|entry| entry[Self::COMMAND].as_str())
            .map(String::from)
            .collect()
    }

    pub(crate) fn includes(commands: &[String], wanted: &str) -> bool {
        commands.iter().any(|command| command == wanted)
    }

    fn entries(report: &serde_json::Value) -> Vec<serde_json::Value> {
        report[Self::TOOLCHAINS]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn count_of(commands: &[String], wanted: &str) -> usize {
        commands.iter().filter(|command| *command == wanted).count()
    }

    fn reports_one_entry(files: &[(&str, &str)], expected: (&str, &str, &str)) -> HandlerResult {
        let (command, requirement, install) = expected;
        let project = Self::project(files)?;
        let report = Self::report(&mut Self::command(&project))?;
        assert_eq!(Self::commands(&report), [command], "{report}");
        let entry = &report[Self::TOOLCHAINS][0];
        assert_eq!(entry[Self::REQUIREMENT], requirement, "{report}");
        assert_eq!(entry[Self::INSTALL], install, "{report}");
        Ok(())
    }
}

#[test]
fn a_project_is_told_only_about_what_it_uses() -> HandlerResult {
    let project = BackendDoctor::project(&BackendDoctor::PAGE_ONLY)?;
    let report = BackendDoctor::report(&mut BackendDoctor::command(&project))?;
    let (ready, human) = BackendDoctor::human(&mut BackendDoctor::command(&project))?;
    assert!(BackendDoctor::entries(&report).is_empty(), "{report}");
    assert!(ready, "{human}");
    assert!(human.contains(BackendDoctor::NO_TOOLCHAIN), "{human}");
    Ok(())
}

#[test]
fn yon_sources_report_only_the_runtime_toolchains_the_project_uses() -> HandlerResult {
    let project = BackendDoctor::project(&BackendDoctor::PYTHON_AND_JAVA)?;
    let report = BackendDoctor::report(&mut BackendDoctor::command(&project))?;
    let commands = BackendDoctor::commands(&report);
    assert!(
        BackendDoctor::includes(&commands, HandlerToolchain::PYTHON),
        "{commands:?}"
    );
    assert!(
        BackendDoctor::includes(&commands, BackendDoctor::JAVA),
        "{commands:?}"
    );
    assert!(
        !BackendDoctor::includes(&commands, BackendDoctor::BUN),
        "{commands:?}"
    );
    Ok(())
}

#[test]
fn yon_runtime_checks_use_resolved_overrides_without_disclosing_them() -> HandlerResult {
    let project = BackendDoctor::project(&BackendDoctor::JAVASCRIPT_CONTROLLER)?;
    let mut json_command = BackendDoctor::command(&project);
    json_command.env(BackendDoctor::JAVASCRIPT_RUNTIME, BackendDoctor::CANARY);
    let json = BackendDoctor::json_text(&mut json_command)?;
    let mut human_command = BackendDoctor::command(&project);
    human_command.env(BackendDoctor::JAVASCRIPT_RUNTIME, BackendDoctor::CANARY);
    let (_ready, human) = BackendDoctor::human(&mut human_command)?;
    let report: serde_json::Value = serde_json::from_str(&json)?;
    let javascript = &report[BackendDoctor::TOOLCHAINS][0];
    assert_eq!(
        javascript[BackendDoctor::COMMAND],
        BackendDoctor::JAVASCRIPT_RUNTIME,
        "{json}"
    );
    assert_eq!(
        javascript[BackendDoctor::STATE][BackendDoctor::STATE],
        BackendDoctor::MISSING,
        "{json}"
    );
    assert!(!human.contains(BackendDoctor::CANARY), "{human}");
    assert!(!json.contains(BackendDoctor::CANARY), "{json}");
    assert!(human.contains(BackendDoctor::JAVASCRIPT_RUNTIME), "{human}");
    Ok(())
}

#[test]
fn fsharp_and_csharp_handlers_report_dotnet_once() -> HandlerResult {
    let project = BackendDoctor::project(&BackendDoctor::FSHARP_AND_CSHARP)?;
    let report = BackendDoctor::report(&mut BackendDoctor::command(&project))?;
    let commands = BackendDoctor::commands(&report);
    assert_eq!(
        BackendDoctor::count_of(&commands, BackendDoctor::DOTNET),
        1,
        "{commands:?}"
    );
    Ok(())
}

#[test]
fn go_handlers_report_the_go_compiler_once() -> HandlerResult {
    BackendDoctor::reports_one_entry(&BackendDoctor::GO_FILES, BackendDoctor::GO_ENTRY)
}

#[test]
fn dart_handlers_report_the_dart_compiler_once() -> HandlerResult {
    BackendDoctor::reports_one_entry(&BackendDoctor::DART_FILES, BackendDoctor::DART_ENTRY)
}

#[test]
fn ruby_handlers_report_the_ruby_runtime_once() -> HandlerResult {
    BackendDoctor::reports_one_entry(&BackendDoctor::RUBY_FILES, BackendDoctor::RUBY_ENTRY)
}

#[test]
fn lua_handlers_report_the_lua_runtime_once() -> HandlerResult {
    BackendDoctor::reports_one_entry(&BackendDoctor::LUA_FILES, BackendDoctor::LUA_ENTRY)
}
