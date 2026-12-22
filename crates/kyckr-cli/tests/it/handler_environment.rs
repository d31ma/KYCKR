use crate::handler_project::{HandlerProject, HandlerResult};
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use std::error::Error;
use std::process::Output;

struct HandlerEnvironment;

impl HandlerEnvironment {
    const REGION: (&'static str, &'static str) = ("HD_REGION", "hd-region-canary-7311");
    const TOKEN: (&'static str, &'static str) = ("APP_TOKEN", "app-token-canary-5521");
    const OTHER: (&'static str, &'static str) = ("OTHER_SECRET", "other-secret-canary-9043");
    const ALLOWLIST: &'static str = r#"["HD_*", "APP_TOKEN"]"#;
    const SETTINGS_PATH: &'static str = "server/application.json";
    const ROUTE: &'static str = "/environment";
    const REFUSED_CODE: &'static str = "YC2010";
    const EVERY_VARIABLE: &'static str = "every variable";
    const OWN_VARIABLES: &'static str = "own variables of yckr --k";
    const REFUSED: [(&'static str, &'static str, &'static str); 3] = [
        (r#"["*"]"#, "\"*\"", Self::EVERY_VARIABLE),
        (r#"["HD_*", "YON_*"]"#, "\"YON_*\"", Self::OWN_VARIABLES),
        (r#"["HTTPS_PROXY"]"#, "\"HTTPS_PROXY\"", Self::OWN_VARIABLES),
    ];
    const JAVASCRIPT_EXTENSION: &'static str = "js";
    const PYTHON_EXTENSION: &'static str = "py";
    const GO_EXTENSION: &'static str = "go";
    const WORKERS: [(&'static str, &'static str); 3] = [
        (Self::JAVASCRIPT_EXTENSION, "server/workers/environment.js"),
        (Self::PYTHON_EXTENSION, "server/workers/environment.py"),
        (Self::GO_EXTENSION, "server/workers/environment.go"),
    ];
    const JAVASCRIPT: &'static str = r"
export class Handler {
  static GET() {
    return {
      region: process.env.HD_REGION ?? null,
      token: process.env.APP_TOKEN ?? null,
      other: process.env.OTHER_SECRET ?? null,
    }
  }
}
";
    const PYTHON: &'static str = r#"
import os


class Handler:
    @staticmethod
    def GET(request):
        return {
            "region": os.environ.get("HD_REGION"),
            "token": os.environ.get("APP_TOKEN"),
            "other": os.environ.get("OTHER_SECRET"),
        }
"#;
    const GO: &'static str = r#"package main

import "os"

type Handler struct{}

func (Handler) GET() any {
	answer := map[string]any{}
	for key, name := range map[string]string{"region": "HD_REGION", "token": "APP_TOKEN", "other": "OTHER_SECRET"} {
		if value, found := os.LookupEnv(name); found {
			answer[key] = value
		} else {
			answer[key] = nil
		}
	}
	return answer
}
"#;
    const TEST_SETUP_PATH: &'static str = "server/tests/EnvironmentTestSetup.js";
    const TEST_SETUP: &'static str =
        "@TestSetup()\nclass EnvironmentTestSetup {\n  static configure() { return {}; }\n}\n";
    const TEST_UNIT_PATH: &'static str = "server/tests/EnvironmentTest.js";
    const TEST_CASE: &'static str = "testConfiguredVariables";

    fn project(allowlist: Option<&str>) -> Result<HandlerProject, Box<dyn Error>> {
        let project = HandlerProject::new()?;
        if let Some(allowlist) = allowlist {
            project.write(
                Self::SETTINGS_PATH,
                &format!(r#"{{"server":{{"environment":{allowlist}}}}}"#),
            )?;
        }
        project.write(Self::worker(Self::JAVASCRIPT_EXTENSION), Self::JAVASCRIPT)?;
        project.write(Self::worker(Self::PYTHON_EXTENSION), Self::PYTHON)?;
        project.write(Self::worker(Self::GO_EXTENSION), Self::GO)?;
        Ok(project)
    }

    fn worker(extension: &str) -> &'static str {
        Self::WORKERS
            .iter()
            .find(|(worker, _)| *worker == extension)
            .map_or_else(
                || panic!("no environment worker uses .{extension}"),
                |(_, source)| *source,
            )
    }

    fn usable(extension: &str) -> bool {
        extension != Self::GO_EXTENSION || HandlerToolchain::checked_on_unix("go", "version")
    }

    fn invoked(project: &HandlerProject, extension: &str) -> Result<Output, Box<dyn Error>> {
        let mut command = project.invoke(Self::worker(extension));
        command.args(["--route", Self::ROUTE, "--method", "GET"]);
        if extension == Self::PYTHON_EXTENSION {
            command.args(["--python-runtime", HandlerToolchain::PYTHON]);
        }
        for (name, value) in [Self::REGION, Self::TOKEN, Self::OTHER] {
            command.env(name, value);
        }
        HandlerProject::output(&mut command)
    }

    fn assert_no_value_in(text: &str) {
        for (name, value) in [Self::REGION, Self::TOKEN, Self::OTHER] {
            assert!(!text.contains(value), "the value of {name} leaked: {text}");
        }
    }

    fn refused(entry: &str) -> (&'static str, &'static str, &'static str) {
        Self::REFUSED
            .into_iter()
            .find(|(_, refused, _)| *refused == entry)
            .unwrap_or_else(|| panic!("no refused allowlist names {entry}"))
    }

    fn assert_only_configured_reach(extension: &str) -> HandlerResult {
        let project = Self::project(Some(Self::ALLOWLIST))?;
        let output = Self::invoked(&project, extension)?;
        let body = HandlerProject::body(&output)?;
        assert_eq!(body["region"], Self::REGION.1, "{extension}");
        assert_eq!(body["token"], Self::TOKEN.1, "{extension}");
        assert_eq!(body["other"], serde_json::Value::Null, "{extension}");
        Self::assert_no_value_in(&HandlerProject::text(&output.stderr));
        let stdout = HandlerProject::text(&output.stdout);
        assert!(!stdout.contains(Self::OTHER.1), "{stdout}");
        Ok(())
    }

    fn assert_refused(entry: &str) -> HandlerResult {
        let (allowlist, entry, reason) = Self::refused(entry);
        let project = Self::project(Some(allowlist))?;
        let output = Self::invoked(&project, Self::JAVASCRIPT_EXTENSION)?;
        let stderr = HandlerProject::text(&output.stderr);
        assert!(!output.status.success(), "{allowlist}");
        assert!(stderr.contains(Self::REFUSED_CODE), "{stderr}");
        assert!(stderr.contains(entry), "{stderr}");
        assert!(stderr.contains(reason), "{stderr}");
        Self::assert_no_value_in(&stderr);
        Self::assert_no_value_in(&HandlerProject::text(&output.stdout));
        Ok(())
    }
}

fn only_the_configured_variables_reach(extension: &str) {
    if !HandlerEnvironment::usable(extension) {
        return;
    }
    HandlerEnvironment::assert_only_configured_reach(extension)
        .unwrap_or_else(|error| panic!("{extension}: {error}"));
}

fn the_entry_is_refused(entry: &str) {
    HandlerEnvironment::assert_refused(entry).unwrap_or_else(|error| panic!("{entry}: {error}"));
}

one_test_per_case!(
    configured_variables_reach_the_handler_and_others_do_not,
    only_the_configured_variables_reach,
    all HandlerEnvironment::WORKERS.map(|(extension, _)| extension),
    [
        javascript => "js",
        python => "py",
        go => "go",
    ]
);

one_test_per_case!(
    a_refused_pattern_stops_the_invocation_and_names_the_entry_but_no_value,
    the_entry_is_refused,
    all HandlerEnvironment::REFUSED.map(|(_, entry, _)| entry),
    [
        every_variable => "\"*\"",
        a_yon_prefix => "\"YON_*\"",
        a_proxy_name => "\"HTTPS_PROXY\"",
    ]
);

#[test]
fn without_configuration_handlers_get_no_application_variables() -> HandlerResult {
    let project = HandlerEnvironment::project(None)?;
    let output = HandlerEnvironment::invoked(&project, HandlerEnvironment::JAVASCRIPT_EXTENSION)?;
    let body = HandlerProject::body(&output)?;
    assert_eq!(body["region"], serde_json::Value::Null);
    assert_eq!(body["token"], serde_json::Value::Null);
    assert_eq!(body["other"], serde_json::Value::Null);
    Ok(())
}

#[test]
fn test_units_get_the_configured_variables_and_no_others() -> HandlerResult {
    let project = HandlerEnvironment::project(Some(HandlerEnvironment::ALLOWLIST))?;
    project.write_status_controller()?;
    project.write(
        HandlerEnvironment::TEST_SETUP_PATH,
        HandlerEnvironment::TEST_SETUP,
    )?;
    project.write(
        HandlerEnvironment::TEST_UNIT_PATH,
        &format!(
            "@Test(EnvironmentTestSetup)\nexport default class EnvironmentTest {{\n  async {}() {{\n    Assert.equals('{}', process.env.HD_REGION ?? null)\n    Assert.equals(null, process.env.OTHER_SECRET ?? null)\n  }}\n}}\n",
            HandlerEnvironment::TEST_CASE,
            HandlerEnvironment::REGION.1
        ),
    )?;
    let mut command = project.kyckr_test();
    command
        .env(HandlerEnvironment::REGION.0, HandlerEnvironment::REGION.1)
        .env(HandlerEnvironment::OTHER.0, HandlerEnvironment::OTHER.1);
    let output = HandlerProject::output(&mut command)?;
    let stdout = HandlerProject::text(&output.stdout);
    let stderr = HandlerProject::text(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains(HandlerEnvironment::TEST_CASE), "{stdout}");
    Ok(())
}
