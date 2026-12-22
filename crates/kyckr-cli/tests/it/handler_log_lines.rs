use crate::application_settings::ApplicationSettings;
use crate::handler_project::{HandlerProject, HandlerResult};
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use std::process::{Command, Output};

pub(crate) struct LogCase {
    extension: &'static str,
    pub(crate) program: &'static str,
    pub(crate) flag: &'static str,
    pub(crate) controller: &'static str,
}

impl LogCase {
    pub(crate) const JAVASCRIPT: Self = Self {
        extension: "js",
        program: "node",
        flag: "--version",
        controller: "@RequestRoute('/logs')\n@Public\nexport class LogsController {\n  /** @returns {string[]} */\n  @GetRoute\n  getLogs() {\n    YonLog.debug('hidden detail')\n    YonLog.info('slow upstream', { upstream_ms: 812 })\n    return ['ok']\n  }\n}\n",
    };

    const TYPESCRIPT: Self = Self {
        extension: "ts",
        program: "node",
        flag: "--version",
        controller: "@RequestRoute(\"/logs\")\n@Public\nclass LogsController {\n  @GetRoute\n  getLogs(): string[] {\n    YonLog.debug(\"hidden detail\")\n    YonLog.info(\"slow upstream\", { upstream_ms: 812 })\n    return [\"ok\"]\n  }\n}\n",
    };

    const PYTHON: Self = Self {
        extension: "py",
        program: HandlerToolchain::PYTHON,
        flag: "--version",
        controller: "@request_route(\"/logs\")\n@public\nclass LogsController:\n    @get_route\n    def get_logs(self) -> list[str]:\n        YonLog.debug(\"hidden detail\")\n        YonLog.info(\"slow upstream\", {\"upstream_ms\": 812})\n        return [\"ok\"]\n",
    };

    const RUBY: Self = Self {
        extension: "rb",
        program: "ruby",
        flag: "--version",
        controller: "#[RequestRoute(\"/logs\")]\n#[Public]\nclass LogsController\n  # @return [Array<String>]\n  #[GetRoute]\n  def get_logs\n    YonLog.debug(\"hidden detail\")\n    YonLog.info(\"slow upstream\", { \"upstream_ms\" => 812 })\n    [\"ok\"]\n  end\nend\n",
    };

    const LUA: Self = Self {
        extension: "lua",
        program: "lua",
        flag: "-v",
        controller: "-- @RequestRoute(\"/logs\")\n-- @Public\n---@class LogsController\nLogsController = {}\n\n---@return string[]\n-- @GetRoute\nfunction LogsController:get_logs()\n  YonLog.debug(\"hidden detail\")\n  YonLog.info(\"slow upstream\", { upstream_ms = 812 })\n  return { \"ok\" }\nend\n",
    };

    const PHP: Self = Self {
        extension: "php",
        program: "php-cgi",
        flag: "--version",
        controller: "<?php\n#[RequestRoute(\"/logs\")]\n#[Public]\nclass LogsController {\n    #[GetRoute]\n    public function getLogs(): array {\n        YonLog::debug('hidden detail');\n        YonLog::info('slow upstream', ['upstream_ms' => 812]);\n        return ['ok'];\n    }\n}\n",
    };

    const JAVA: Self = Self {
        extension: "java",
        program: "javac",
        flag: "--version",
        controller: "@RequestRoute(\"/logs\")\n@Public\nclass LogsController {\n    @GetRoute\n    java.util.List<String> getLogs() {\n        YonLog.debug(\"hidden detail\");\n        YonLog.info(\"slow upstream\", java.util.Map.of(\"upstream_ms\", 812));\n        return java.util.List.of(\"ok\");\n    }\n}\n",
    };

    const KOTLIN: Self = Self {
        extension: "kt",
        program: "kotlinc",
        flag: "-version",
        controller: "@RequestRoute(\"/logs\")\n@Public\nclass LogsController {\n    @GetRoute\n    fun getLogs(): List<String> {\n        YonLog.debug(\"hidden detail\")\n        YonLog.info(\"slow upstream\", mapOf(\"upstream_ms\" to 812))\n        return listOf(\"ok\")\n    }\n}\n",
    };

    const GROOVY: Self = Self {
        extension: "groovy",
        program: "groovyc",
        flag: "--version",
        controller: "@RequestRoute('/logs')\n@Public\nclass LogsController {\n    @GetRoute\n    List<String> getLogs() {\n        YonLog.debug('hidden detail')\n        YonLog.info('slow upstream', [upstream_ms: 812])\n        return ['ok']\n    }\n}\n",
    };

    const CSHARP: Self = Self {
        extension: "cs",
        program: "dotnet",
        flag: "--version",
        controller: "using System.Collections.Generic;\n\n[RequestRoute(\"/logs\")]\n[Public]\nclass LogsController {\n    [GetRoute]\n    public List<string> GetLogs() {\n        YonLog.Debug(\"hidden detail\");\n        YonLog.Info(\"slow upstream\", new Dictionary<string, object?> { [\"upstream_ms\"] = 812 });\n        return new List<string> { \"ok\" };\n    }\n}\n",
    };

    const FSHARP: Self = Self {
        extension: "fs",
        program: "dotnet",
        flag: "--version",
        controller: "[<RequestRoute(\"/logs\")>]\n[<Public>]\ntype LogsController() =\n    [<GetRoute>]\n    member this.GetLogs() : string list =\n        YonLog.Debug(\"hidden detail\")\n        YonLog.Info(\"slow upstream\", dict [ \"upstream_ms\", box 812 ])\n        [ \"ok\" ]\n",
    };

    const RUST: Self = Self {
        extension: "rs",
        program: "rustc",
        flag: "--version",
        controller: "#[RequestRoute(\"/logs\")]\n#[Public]\nstruct LogsController {}\nimpl LogsController {\n    fn new() -> Self { Self {} }\n\n    #[GetRoute]\n    fn get_logs(&self) -> Vec<String> {\n        YonLog::debug(\"hidden detail\", ());\n        YonLog::info(\"slow upstream\", Json::map([(\"upstream_ms\", 812)]));\n        vec![String::from(\"ok\")]\n    }\n}\n",
    };

    const DART: Self = Self {
        extension: "dart",
        program: "dart",
        flag: "--version",
        controller: "@RequestRoute(\"/logs\")\n@Public\nclass LogsController {\n  @GetRoute\n  List<String> getLogs() {\n    YonLog.debug('hidden detail');\n    YonLog.info('slow upstream', {'upstream_ms': 812});\n    return ['ok'];\n  }\n}\n",
    };

    const GO: Self = Self {
        extension: "go",
        program: "go",
        flag: "version",
        controller: "// @RequestRoute(\"/logs\")\n// @Public\ntype LogsController struct {\n}\n\n// @GetRoute\nfunc (controller *LogsController) GetLogs() []string {\n\tYonLog.Debug(\"hidden detail\")\n\tYonLog.Info(\"slow upstream\", map[string]any{\"upstream_ms\": 812})\n\treturn []string{\"ok\"}\n}\n",
    };

    const CPP: Self = Self {
        extension: "hpp",
        program: "clang++",
        flag: "--version",
        controller: "#pragma once\n#include <string>\n#include <vector>\n\nclass [[RequestRoute(\"/logs\")]] [[Public]] LogsController {\npublic:\n    [[GetRoute]]\n    std::vector<std::string> getLogs() {\n        yckr::yon::YonLog::debug(\"hidden detail\");\n        yckr::yon::YonLog::info(\"slow upstream\", {{\"upstream_ms\", 812}});\n        return {std::string(\"ok\")};\n    }\n};\n",
    };

    const ALL: [Self; 15] = [
        Self::JAVASCRIPT,
        Self::TYPESCRIPT,
        Self::PYTHON,
        Self::RUBY,
        Self::LUA,
        Self::PHP,
        Self::JAVA,
        Self::KOTLIN,
        Self::GROOVY,
        Self::CSHARP,
        Self::FSHARP,
        Self::RUST,
        Self::DART,
        Self::GO,
        Self::CPP,
    ];
    pub(crate) const ROUTE: &'static str = "/logs";
    const MESSAGE: &'static str = "slow upstream";
    const WARN: &'static str = "warn";
    const OFF: &'static str = "off";
    const OLD_LEVEL_WORDS: [&'static str; 4] = ["TAC", "HANDLER", "LOG", "LEVEL"];
    const OLD_NAME_SEPARATOR: &'static str = "_";
    const STDERR_SETTING: &'static str = "TAC_HANDLER_STDERR";
    const HIDDEN: &'static str = "hidden detail";
    const TEST_SETUP_PATH: &'static str = "server/tests/LoggingTestSetup.js";
    const TEST_SETUP: &'static str =
        "@TestSetup()\nclass LoggingTestSetup {\n  static configure() { return {}; }\n}\n";
    const TEST_UNIT_PATH: &'static str = "server/tests/LoggingTest.js";
    const TEST_UNIT: &'static str = "@Test(LoggingTestSetup)\nexport default class LoggingTest {\n  async testWritesALogLine() {\n    YonLog.warn('from a test', { step: 1 })\n    Assert.equals(1, 1)\n  }\n}\n";

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|case| case.extension == extension)
            .unwrap_or_else(|| panic!("no log case uses .{extension}"))
    }

    pub(crate) fn entry(&self) -> String {
        format!("server/controllers/LogsController.{}", self.extension)
    }

    fn project(&self) -> Result<HandlerProject, Box<dyn std::error::Error>> {
        let project = HandlerProject::new()?;
        project.write(&self.entry(), self.controller)?;
        Ok(project)
    }

    fn command(&self, project: &HandlerProject) -> Command {
        let mut command = project.invoke(&self.entry());
        command
            .args(["--route", Self::ROUTE, "--method", "get"])
            .env_remove(Self::STDERR_SETTING);
        if self.extension == Self::PYTHON.extension {
            command.args(["--python-runtime", self.program]);
        }
        command
    }

    fn invoked(&self, project: &HandlerProject) -> Result<Output, Box<dyn std::error::Error>> {
        HandlerProject::output(&mut self.command(project))
    }

    fn old_level_name() -> String {
        Self::OLD_LEVEL_WORDS.join(Self::OLD_NAME_SEPARATOR)
    }

    fn assert_answer(output: &Output) -> HandlerResult {
        let response = HandlerProject::response(output)?;
        assert_eq!(response["status"], 200, "{response}");
        assert_eq!(
            HandlerProject::body(output)?,
            serde_json::json!(["ok"]),
            "{response}"
        );
        Ok(())
    }

    fn assert_logs(&self) -> HandlerResult {
        let project = self.project()?;
        let output = self.invoked(&project)?;
        let stderr = HandlerProject::text(&output.stderr);
        Self::assert_answer(&output)?;
        let logs = HandlerProject::events(&stderr);
        assert_eq!(logs.len(), 1, "{}: {stderr}", self.extension);
        let log = &logs[0];
        assert_eq!(log["level"], "info", "{}: {log}", self.extension);
        assert_eq!(log["message"], Self::MESSAGE, "{}: {log}", self.extension);
        assert_eq!(
            log["fields"]["upstream_ms"], 812,
            "{}: {log}",
            self.extension
        );
        assert_eq!(log["truncated"], false, "{}: {log}", self.extension);
        assert_eq!(log["route"], Self::ROUTE, "{}: {log}", self.extension);
        assert_eq!(
            log["handler"].as_str(),
            Some(self.entry().as_str()),
            "{}: {log}",
            self.extension
        );
        assert!(
            log["request_id"].as_str().is_some_and(|id| !id.is_empty()),
            "{}: {log}",
            self.extension
        );
        assert!(
            !stderr.contains(Self::HIDDEN),
            "{}: {stderr}",
            self.extension
        );
        Ok(())
    }
}

fn writes_one_log_line_in(extension: &str) {
    let case = LogCase::named(extension);
    if !HandlerToolchain::checked(case.program, case.flag) {
        return;
    }
    case.assert_logs()
        .unwrap_or_else(|error| panic!("{extension}: {error}"));
}

one_test_per_case!(
    a_handler_writes_a_log_line,
    writes_one_log_line_in,
    all LogCase::ALL.map(|case| case.extension),
    [
        javascript => "js",
        typescript => "ts",
        python => "py",
        ruby => "rb",
        lua => "lua",
        php => "php",
        java => "java",
        kotlin => "kt",
        groovy => "groovy",
        csharp => "cs",
        fsharp => "fs",
        rust => "rs",
        dart => "dart",
        go => "go",
        cpp => "hpp",
    ]
);

#[test]
fn a_test_unit_writes_the_same_log_lines_under_kyckr_test() -> HandlerResult {
    let case = &LogCase::JAVASCRIPT;
    if !HandlerToolchain::checked(case.program, case.flag) {
        return Ok(());
    }
    let project = HandlerProject::new()?;
    project.write_status_controller()?;
    project.write(LogCase::TEST_SETUP_PATH, LogCase::TEST_SETUP)?;
    project.write(LogCase::TEST_UNIT_PATH, LogCase::TEST_UNIT)?;
    let output = HandlerProject::output(&mut project.kyckr_test())?;
    let stdout = HandlerProject::text(&output.stdout);
    let stderr = HandlerProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    let logs = HandlerProject::events(&stderr);
    assert_eq!(logs.len(), 1, "{stderr}");
    assert_eq!(logs[0]["level"], "warn");
    assert_eq!(logs[0]["message"], "from a test");
    assert_eq!(logs[0]["fields"]["step"], 1);
    assert_eq!(logs[0]["handler"], LogCase::TEST_UNIT_PATH);
    Ok(())
}

#[test]
fn handlers_loglevel_warn_in_the_application_file_hides_an_info_line() -> HandlerResult {
    let case = &LogCase::JAVASCRIPT;
    if !HandlerToolchain::checked(case.program, case.flag) {
        return Ok(());
    }
    let project = case.project()?;
    ApplicationSettings::set_log_level(project.root(), LogCase::WARN)?;
    let output = case.invoked(&project)?;
    let stderr = HandlerProject::text(&output.stderr);
    LogCase::assert_answer(&output)?;
    assert!(HandlerProject::events(&stderr).is_empty(), "{stderr}");
    Ok(())
}

#[test]
fn the_old_log_level_variable_set_to_off_has_no_effect() -> HandlerResult {
    let case = &LogCase::JAVASCRIPT;
    if !HandlerToolchain::checked(case.program, case.flag) {
        return Ok(());
    }
    let project = case.project()?;
    let mut command = case.command(&project);
    command.env(LogCase::old_level_name(), LogCase::OFF);
    let output = HandlerProject::output(&mut command)?;
    let stderr = HandlerProject::text(&output.stderr);
    LogCase::assert_answer(&output)?;
    let logs = HandlerProject::events(&stderr);
    assert_eq!(logs.len(), 1, "{stderr}");
    assert_eq!(logs[0]["message"], LogCase::MESSAGE, "{stderr}");
    Ok(())
}
