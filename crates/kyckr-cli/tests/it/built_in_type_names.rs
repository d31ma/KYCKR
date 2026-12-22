use crate::coverage_project::CoverageProject;
#[cfg(unix)]
use crate::served_project::ProbeProject;
use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

struct BuiltInTypeNames {
    extension: &'static str,
    program: &'static str,
    shared: &'static str,
    error_handler: &'static str,
}

impl BuiltInTypeNames {
    const NAME: &'static str = "UnexpectedError";
    const FREE_NAME: &'static str = "UnexpectedFailure";
    const APPLICATION: &'static str = "{\"visibility\":{\"check\":false}}";
    const PASSED: &'static str = "passed, 0 failed.";
    const GO: Self = Self {
        extension: "go",
        program: "go",
        shared: "type UnexpectedError struct{}\n\nfunc (failure *UnexpectedError) Number() int {\n\treturn 7\n}\n",
        error_handler: "// @ErrorHandler\ntype AppErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *AppErrorHandler) Unexpected(failure error) int {\n\treturn (&UnexpectedError{}).Number()\n}\n",
    };
    const JAVA: Self = Self {
        extension: "java",
        program: "java",
        shared: "class UnexpectedError {\n    int number() {\n        return 7;\n    }\n}\n",
        error_handler: "@ErrorHandler\nclass AppErrorHandler {\n    @HandlesError\n    int unexpected(Exception failure) {\n        return new UnexpectedError().number();\n    }\n}\n",
    };
    const GROOVY: Self = Self {
        extension: "groovy",
        program: "groovy",
        shared: "class UnexpectedError {\n    int number() {\n        return 7\n    }\n}\n",
        error_handler: "@ErrorHandler\nclass AppErrorHandler {\n    @HandlesError\n    int unexpected(Exception failure) {\n        return new UnexpectedError().number()\n    }\n}\n",
    };
    const CSHARP: Self = Self {
        extension: "cs",
        program: "dotnet",
        shared: "public sealed class UnexpectedError {\n    public int Number() {\n        return 7;\n    }\n}\n",
        error_handler: "[ErrorHandler]\nclass AppErrorHandler {\n    [HandlesError]\n    public int Unexpected(System.Exception failure) {\n        return new UnexpectedError().Number();\n    }\n}\n",
    };
    const KOTLIN: Self = Self {
        extension: "kt",
        program: "kotlinc",
        shared: "class UnexpectedError {\n    fun number(): Int {\n        return 7\n    }\n}\n",
        error_handler: "@ErrorHandler\nclass AppErrorHandler {\n    @HandlesError\n    fun unexpected(failure: Exception): Int {\n        return UnexpectedError().number()\n    }\n}\n",
    };
    const DART: Self = Self {
        extension: "dart",
        program: "dart",
        shared: "class UnexpectedError {\n  int number() {\n    return 7;\n  }\n}\n",
        error_handler: "@ErrorHandler\nclass AppErrorHandler {\n  @HandlesError\n  int unexpected(Exception failure) {\n    return UnexpectedError().number();\n  }\n}\n",
    };
    const RUST: Self = Self {
        extension: "rs",
        program: "rustc",
        shared: "pub struct UnexpectedError {}\n\nimpl UnexpectedError {\n    pub fn number(&self) -> i32 {\n        7\n    }\n}\n",
        error_handler: "#[ErrorHandler]\nstruct AppErrorHandler {}\n\nimpl AppErrorHandler {\n    fn new() -> Self {\n        Self {}\n    }\n\n    #[HandlesError]\n    fn unexpected(&self, error: &std::io::Error) -> i32 {\n        UnexpectedError {}.number()\n    }\n}\n",
    };
    const PHP: Self = Self {
        extension: "php",
        program: "php",
        shared: "<?php\nclass UnexpectedError {\n    public function number(): int {\n        return 7;\n    }\n}\n",
        error_handler: "<?php\n#[ErrorHandler]\nclass AppErrorHandler {\n    #[HandlesError]\n    public function unexpected(Exception $error): int {\n        return (new UnexpectedError())->number();\n    }\n}\n",
    };
    const PYTHON: Self = Self {
        extension: "py",
        program: "python3",
        shared: "class UnexpectedError:\n    def number(self) -> int:\n        return 7\n",
        error_handler: "@ErrorHandler\nclass AppErrorHandler:\n    @HandlesError\n    def unexpected(self, error: Exception) -> int:\n        return UnexpectedError().number()\n",
    };
    const RUBY: Self = Self {
        extension: "rb",
        program: "ruby",
        shared: "class UnexpectedError\n  # @return [Integer]\n  def number\n    7\n  end\nend\n",
        error_handler: "#[ErrorHandler]\nclass AppErrorHandler\n  # @param error [StandardError]\n  # @return [Integer]\n  #[HandlesError]\n  def unexpected(error)\n    UnexpectedError.new.number\n  end\nend\n",
    };
    const JAVASCRIPT: Self = Self {
        extension: "js",
        program: "node",
        shared: "export class UnexpectedError {\n  /** @returns {number} */\n  number() { return 7 }\n}\n",
        error_handler: "import { UnexpectedError } from '../shared/UnexpectedError.js'\n\n@ErrorHandler\nexport class AppErrorHandler {\n  /**\n   * @param {Error} error\n   * @returns {number}\n   */\n  @HandlesError\n  unexpected(error) { return new UnexpectedError().number() }\n}\n",
    };
    const TYPESCRIPT: Self = Self {
        extension: "ts",
        program: "node",
        shared: "export class UnexpectedError {\n  number(): number { return 7 }\n}\n",
        error_handler: "import { UnexpectedError } from '../shared/UnexpectedError.ts'\n\n@ErrorHandler\nexport class AppErrorHandler {\n  @HandlesError\n  unexpected(error: Error): number { return new UnexpectedError().number() }\n}\n",
    };
    const LUA: Self = Self {
        extension: "lua",
        program: "lua",
        shared: "---@class UnexpectedError\nUnexpectedError = {}\n\n---@return integer\nfunction UnexpectedError.number()\n  return 7\nend\n",
        error_handler: "-- @ErrorHandler\n---@class AppErrorHandler\nAppErrorHandler = {}\n\n---@param failure Error\n---@return integer\n-- @HandlesError\nfunction AppErrorHandler:unexpected(failure)\n  return UnexpectedError.number()\nend\n",
    };

    fn project(&self, name: &str) -> Result<CoverageProject, Box<dyn Error>> {
        let project = CoverageProject::with_controller_units(self.extension)?;
        let extension = self.extension;
        project.write("server/application.json", Self::APPLICATION)?;
        project.write(
            &format!("server/shared/{name}.{extension}"),
            &self.shared.replace(Self::NAME, name),
        )?;
        project.write(
            &format!("server/controllers/AppErrorHandler.{extension}"),
            &self.error_handler.replace(Self::NAME, name),
        )?;
        Ok(project)
    }

    fn controller(&self) -> String {
        format!("server/controllers/StatusController.{}", self.extension)
    }

    fn route(project: &CoverageProject, controller: &str) -> Result<&'static str, Box<dyn Error>> {
        let source = std::fs::read_to_string(project.path().join(controller))?;
        if source.contains("/api/status") {
            return Ok("/api/status");
        }
        Ok("/status")
    }

    fn run(
        project: &CoverageProject,
        arguments: &[&str],
    ) -> Result<(bool, String), Box<dyn Error>> {
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(arguments)
            .current_dir(project.path())
            .output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        Ok((output.status.success(), format!("{stdout}{stderr}")))
    }

    fn invoke(&self, project: &CoverageProject) -> Result<(bool, String), Box<dyn Error>> {
        let controller = self.controller();
        let route = Self::route(project, &controller)?;
        let arguments = [
            "handler",
            "invoke",
            &controller,
            "--target",
            route,
            "--timeout-ms",
            "120000",
        ];
        Self::run(project, &arguments)
    }

    fn unavailable(&self) -> bool {
        let unavailable = !CoverageProject::available(self.program);
        if unavailable {
            eprintln!(
                "skipping type names in {}: {} is unavailable",
                self.extension, self.program
            );
        }
        unavailable
    }

    fn accepted(&self) -> TestResult {
        if self.unavailable() {
            return Ok(());
        }
        let project = self.project(Self::NAME)?;
        let (answered, answer) = self.invoke(&project)?;
        assert!(answered, "{}: {answer}", self.extension);
        assert!(answer.contains("\"status\": 200"), "{answer}");
        let (passed, report) = Self::run(&project, &["test", "."])?;
        assert!(passed, "{}: {report}", self.extension);
        assert!(report.contains(Self::PASSED), "{report}");
        Ok(())
    }

    fn assert_refused(label: &str, report: &str) {
        for expected in [
            "KY1380",
            "'UnexpectedError' in 'server/shared/UnexpectedError.go'",
        ] {
            assert!(report.contains(expected), "{label}: {report}");
        }
        assert!(!report.contains("YC2004"), "{label}: {report}");
    }
}

#[test]
fn every_go_command_refuses_a_built_in_name_with_the_same_error() -> TestResult {
    let names = BuiltInTypeNames::GO;
    if names.unavailable() {
        return Ok(());
    }
    let project = names.project(BuiltInTypeNames::NAME)?;
    let (answered, answer) = names.invoke(&project)?;
    assert!(!answered, "{answer}");
    BuiltInTypeNames::assert_refused("handler invoke", &answer);
    for arguments in [vec!["test", "."], vec!["test", "--coverage", "."]] {
        let (passed, report) = BuiltInTypeNames::run(&project, &arguments)?;
        assert!(!passed, "{report}");
        BuiltInTypeNames::assert_refused(&arguments.join(" "), &report);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn kyckr_serve_refuses_a_go_type_with_a_built_in_name() -> TestResult {
    let names = BuiltInTypeNames::GO;
    if names.unavailable() {
        return Ok(());
    }
    let units = names.project(BuiltInTypeNames::NAME)?;
    let controller = std::fs::read_to_string(units.path().join(names.controller()))?;
    let project = ProbeProject::server_only(&[
        ("server/application.json", BuiltInTypeNames::APPLICATION),
        (&names.controller(), &controller),
        ("server/shared/UnexpectedError.go", names.shared),
    ])?;
    let refusal = ProbeProject::refusal(project.command(&[]))?;
    BuiltInTypeNames::assert_refused("serve", &refusal);
    Ok(())
}

#[test]
fn a_go_type_with_a_free_name_runs_and_passes_its_tests() -> TestResult {
    let names = BuiltInTypeNames::GO;
    if names.unavailable() {
        return Ok(());
    }
    let project = names.project(BuiltInTypeNames::FREE_NAME)?;
    let (answered, answer) = names.invoke(&project)?;
    assert!(answered, "{answer}");
    let (passed, report) = BuiltInTypeNames::run(&project, &["test", "."])?;
    assert!(passed, "{report}");
    Ok(())
}

#[test]
fn a_java_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::JAVA.accepted()
}

#[test]
fn a_groovy_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::GROOVY.accepted()
}

#[test]
fn a_csharp_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::CSHARP.accepted()
}

#[test]
fn a_kotlin_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::KOTLIN.accepted()
}

#[test]
fn a_dart_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::DART.accepted()
}

#[test]
fn a_rust_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::RUST.accepted()
}

#[test]
fn a_php_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::PHP.accepted()
}

#[test]
fn a_python_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::PYTHON.accepted()
}

#[test]
fn a_ruby_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::RUBY.accepted()
}

#[test]
fn a_javascript_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::JAVASCRIPT.accepted()
}

#[test]
fn a_typescript_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::TYPESCRIPT.accepted()
}

#[test]
fn a_lua_type_with_a_built_in_name_runs_and_passes_its_tests() -> TestResult {
    BuiltInTypeNames::LUA.accepted()
}
