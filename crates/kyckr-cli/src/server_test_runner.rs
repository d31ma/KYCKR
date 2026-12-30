use crate::server_test_results::ServerTestResults;
use kyckr::method_coverage::test_units;
use kyckr::{
    ApplicationConfig, Failure, HandlerCancellation, HandlerSource, HandlerSupervisor,
    HandlerSupervisorOptions,
};
use std::path::{Path, PathBuf};
use yckr_contracts::{HandlerProtocolError, HandlerRequest, HandlerResponse, HttpMethod};
use yckr_source::application::ServerOverrides;

pub struct ServerTestRunner;

impl ServerTestRunner {
    const REALM: &'static str = "server";
    const REQUEST_ID: &'static str = "server-test";

    #[must_use]
    pub fn units(project: &Path) -> Vec<PathBuf> {
        test_units::units(project, Self::REALM)
    }

    pub async fn run(
        project: &Path,
        units: &[PathBuf],
        overrides: &ServerOverrides,
        results: &mut ServerTestResults,
    ) -> Result<(), Failure> {
        let application = ApplicationConfig::load_for_server(project, overrides)?;
        let supervisor =
            HandlerSupervisor::new(HandlerSupervisorOptions::from_application(application)?)?
                .timing_each_store_call();
        let extensions = units
            .iter()
            .filter_map(|relative| relative.extension().and_then(|value| value.to_str()))
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>();
        supervisor
            .preflight_languages(extensions.iter().map(String::as_str))
            .await?;
        let sources = HandlerSource::discover_test_units(project, units)?;
        supervisor.preflight_gateways(&sources).await?;
        for (relative, source) in units.iter().zip(&sources) {
            Self::run_unit(relative, source, &supervisor, results).await;
        }
        Ok(())
    }

    async fn run_unit(
        relative: &Path,
        source: &HandlerSource,
        supervisor: &HandlerSupervisor,
        results: &mut ServerTestResults,
    ) {
        let portable = relative.to_string_lossy().replace('\\', "/");
        let response = supervisor
            .invoke(
                source,
                &HandlerRequest::route(Self::REQUEST_ID, "/", HttpMethod::Post),
                &HandlerCancellation::default(),
            )
            .await
            .unwrap_or_else(|failure| Self::unit_did_not_answer(&failure));
        let language = relative
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        results.add_unit(Self::REALM, language, response.error.is_none());
        if let Some(error) = response.error {
            results.unit_failed(&portable, &error.message);
            return;
        }
        let report = response
            .body
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body.data).ok())
            .unwrap_or_default();
        let unit = report["unit"].as_str().unwrap_or(&portable);
        for case in report["cases"].as_array().into_iter().flatten() {
            let name = case["name"].as_str().unwrap_or("<case>");
            results.record(
                unit,
                name,
                case["passed"] == serde_json::Value::Bool(true),
                case["error"].as_str(),
            );
            let called: Vec<String> = case["called"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|key| key.as_str().map(str::to_owned))
                .collect();
            results.add_calls(Self::REALM, &format!("{unit}.{name}"), &called);
        }
    }

    fn unit_did_not_answer(failure: &Failure) -> HandlerResponse {
        let diagnostic = &failure.diagnostics()[0];
        HandlerResponse::error(
            Self::REQUEST_ID,
            500,
            HandlerProtocolError::new(
                diagnostic.code.to_string(),
                format!("{}: {}", diagnostic.code, diagnostic.message),
            ),
        )
    }
}

#[cfg(test)]
#[path = "server_test_runner_tests.rs"]
mod server_test_runner_tests;
