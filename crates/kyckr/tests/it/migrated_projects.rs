#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::fixture_folder::FixtureFolder;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use std::path::{Path, PathBuf};
use std::time::Duration;
use yckr_contracts::{HandlerRequest, HandlerResponse, HttpMethod};

struct MigratedFixture;

impl MigratedFixture {
    const ROOT: &'static str = "tests/fixtures/migrate";
    const INPUT: &'static str = "input";
    const MIGRATED: &'static str = "migrated";

    fn copy(kind: &str, case: &str) -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        FixtureFolder::copy(&Self::folder(kind, case), project.path());
        project
    }

    fn folder(kind: &str, case: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(Self::ROOT)
            .join(kind)
            .join(case)
    }
}

struct OldMiddleware {
    case: &'static str,
    extension: &'static str,
    program: &'static str,
    version_flag: &'static str,
}

impl OldMiddleware {
    const ALL: [Self; 9] = [
        Self::new("javascript", "js", "node", Self::LONG_VERSION),
        Self::new(
            "typescript",
            Self::TYPESCRIPT,
            Self::BUN,
            Self::LONG_VERSION,
        ),
        Self::new("python", "py", "python3", Self::LONG_VERSION),
        Self::new("php", "php", "php-cgi", Self::LONG_VERSION),
        Self::new("java", "java", "java", Self::LONG_VERSION),
        Self::new("kotlin", "kt", "kotlinc", "-version"),
        Self::new("csharp", "cs", "dotnet", Self::LONG_VERSION),
        Self::new("rust", "rs", "rustc", Self::LONG_VERSION),
        Self::new("dart", "dart", "dart", Self::LONG_VERSION),
    ];
    const LONG_VERSION: &'static str = "--version";
    const FOLDER_PREFIX: &'static str = "old_middleware_";
    const ROUTE_NAME: &'static str = "middleware";
    const ROUTE: &'static str = "/orders";
    const BEFORE: &'static str = "middleware.before";
    const AFTER: &'static str = "middleware.after";
    const SEEN_OPTIONS: &'static str = "seen-OPTIONS";
    const SEEN_POST: &'static str = "seen-POST";
    const PHASE_HEADER: &'static str = "x-phase";
    const NO_CONTENT: u16 = 204;
    const TYPESCRIPT: &'static str = "ts";
    const BUN: &'static str = "bun";
    const TIMEOUT: Duration = Duration::from_mins(1);

    const fn new(
        case: &'static str,
        extension: &'static str,
        program: &'static str,
        version_flag: &'static str,
    ) -> Self {
        Self {
            case,
            extension,
            program,
            version_flag,
        }
    }

    fn named(case: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|middleware| middleware.case == case)
            .unwrap_or_else(|| panic!("no case named {case:?}"))
    }

    fn is_available(&self) -> bool {
        let found = ProgramProbe::answers(self.program, self.version_flag);
        Toolchain::checked(self.program, found)
    }

    fn project(&self) -> tempfile::TempDir {
        let folder = format!("{}{}", Self::FOLDER_PREFIX, self.case);
        MigratedFixture::copy(MigratedFixture::MIGRATED, &folder)
    }

    fn source(&self, root: &Path) -> HandlerSource {
        let name = format!("{}.{}", Self::ROUTE_NAME, self.extension);
        HandlerSource::discover(root, name)
            .unwrap_or_else(|failure| panic!("{}: {failure}", self.case))
    }

    fn supervisor(&self) -> HandlerSupervisor {
        let mut options = HandlerSupervisorOptions {
            default_timeout: Self::TIMEOUT,
            ..HandlerSupervisorOptions::default()
        };
        if self.extension == Self::TYPESCRIPT {
            options.runtimes.javascript = Self::BUN.into();
        }
        HandlerSupervisor::new(options).expect("supervisor")
    }

    async fn run_phase(
        &self,
        source: &HandlerSource,
        operation: &str,
        method: HttpMethod,
    ) -> HandlerResponse {
        let mut request = HandlerRequest::route(Self::ROUTE_NAME, Self::ROUTE, method);
        request.operation = String::from(operation);
        self.supervisor()
            .invoke(source, &request, &HandlerCancellation::default())
            .await
            .unwrap_or_else(|failure| panic!("{} {operation}: {failure}", self.case))
    }

    async fn assert_phase(
        &self,
        source: &HandlerSource,
        operation: &str,
        method: HttpMethod,
        expected: &str,
    ) {
        let response = self.run_phase(source, operation, method).await;
        let label = format!("{} {operation} {expected}", self.case);
        assert!(response.error.is_none(), "{label}: {:?}", response.error);
        assert_eq!(response.status, Self::NO_CONTENT, "{label}: {response:?}");
        assert_eq!(Self::phase_header(&response), Some(expected), "{label}");
    }

    fn phase_header(response: &HandlerResponse) -> Option<&str> {
        let values = response.headers.get(Self::PHASE_HEADER)?;
        values.first().map(String::as_str)
    }
}

async fn migrated_middleware_runs_its_old_code_in(wanted: &str) {
    let middleware = OldMiddleware::named(wanted);
    if !middleware.is_available() {
        return;
    }
    let project = middleware.project();
    let source = middleware.source(project.path());
    middleware
        .assert_phase(
            &source,
            OldMiddleware::BEFORE,
            HttpMethod::Options,
            OldMiddleware::SEEN_OPTIONS,
        )
        .await;
    middleware
        .assert_phase(
            &source,
            OldMiddleware::AFTER,
            HttpMethod::Options,
            OldMiddleware::SEEN_OPTIONS,
        )
        .await;
    middleware
        .assert_phase(
            &source,
            OldMiddleware::BEFORE,
            HttpMethod::Post,
            OldMiddleware::SEEN_POST,
        )
        .await;
    middleware
        .assert_phase(
            &source,
            OldMiddleware::AFTER,
            HttpMethod::Post,
            OldMiddleware::SEEN_POST,
        )
        .await;
}

one_test_per_case!(
    migrated_middleware_runs_its_old_code_in_both_phases_for_every_method,
    async migrated_middleware_runs_its_old_code_in,
    all OldMiddleware::ALL.iter().map(|middleware| middleware.case),
    [
        javascript => "javascript",
        typescript => "typescript",
        python => "python",
        php => "php",
        java => "java",
        kotlin => "kotlin",
        csharp => "csharp",
        rust => "rust",
        dart => "dart",
    ]
);

struct OldNameProject {
    case: &'static str,
    extension: &'static str,
}

impl OldNameProject {
    const ALL: [Self; 8] = [
        Self::new("javascript", "js"),
        Self::new("python", "py"),
        Self::new("php", "php"),
        Self::new("java", "java"),
        Self::new("kotlin", "kt"),
        Self::new("rust", "rs"),
        Self::new("csharp", "cs"),
        Self::new("go", "go"),
    ];
    const FOLDER_PREFIX: &'static str = "old_names_project_";
    const OLD_NAME_CODES: [&'static str; 2] = ["YC1308", "YC1310"];

    const fn new(case: &'static str, extension: &'static str) -> Self {
        Self { case, extension }
    }

    fn named(case: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|project| project.case == case)
            .unwrap_or_else(|| panic!("no case named {case:?}"))
    }

    fn project(&self) -> tempfile::TempDir {
        let folder = format!("{}{}", Self::FOLDER_PREFIX, self.case);
        MigratedFixture::copy(MigratedFixture::INPUT, &folder)
    }

    fn entry(&self) -> String {
        format!("server/controllers/ProductsController.{}", self.extension)
    }

    fn has_old_name_code(failure: &kyckr::Failure) -> bool {
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| Self::OLD_NAME_CODES.contains(&diagnostic.code.to_string().as_str()))
    }
}

fn old_names_are_refused_before_migration_in(wanted: &str) {
    let old = OldNameProject::named(wanted);
    let project = old.project();
    let failure = HandlerSource::discover(project.path(), old.entry()).expect_err(wanted);
    assert!(
        OldNameProject::has_old_name_code(&failure),
        "{wanted}: {failure}"
    );
}

one_test_per_case!(
    a_project_written_with_the_old_names_is_refused_before_migration,
    old_names_are_refused_before_migration_in,
    all OldNameProject::ALL.iter().map(|project| project.case),
    [
        javascript => "javascript",
        python => "python",
        php => "php",
        java => "java",
        kotlin => "kotlin",
        rust => "rust",
        csharp => "csharp",
        go => "go",
    ]
);

struct MigratedBehaviors;

impl MigratedBehaviors {
    const FOLDER: &'static str = "old_names_javascript_runs_behaviors";
    const ENTRY: &'static str = "server/controllers/ProductsController.js";
    const ROUTE_NAME: &'static str = "behavior_1";
    const ROUTE: &'static str = "/products";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";

    fn is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    async fn answer() -> serde_json::Value {
        let project = MigratedFixture::copy(MigratedFixture::MIGRATED, Self::FOLDER);
        let source = HandlerSource::discover(project.path(), Self::ENTRY).expect("discovery");
        let supervisor =
            HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
        let response = supervisor
            .invoke(
                &source,
                &HandlerRequest::route(Self::ROUTE_NAME, Self::ROUTE, HttpMethod::Get),
                &HandlerCancellation::default(),
            )
            .await
            .expect("invocation");
        assert!(response.error.is_none(), "{:?}", response.error);
        serde_json::from_str(&response.body.expect("body").data).expect("JSON")
    }
}

#[tokio::test]
async fn the_migrated_javascript_project_runs_its_behaviors() {
    if !MigratedBehaviors::is_available() {
        return;
    }
    let body = MigratedBehaviors::answer().await;
    assert_eq!(body["first"], body["cached"]);
    assert_eq!(body["saved"]["operation"], "save");
    assert_eq!(body["configuration"]["calls"], 1);
    assert_eq!(body["validation"]["calls"], 1);
}

struct GoFixture;

impl GoFixture {
    const OLD_MARKERS: &'static str = "go_old_markers_with_a_marker_shaped_literal";
    const INLINE_PARAMETERS: &'static str = "go_old_inline_parameter_markers";
    const GROUPED_MARKERS: &'static str = "go_multi_line_and_grouped_old_markers";
}

#[test]
fn go_migrated_markers_beside_a_marker_shaped_literal_are_discovered() {
    let project = MigratedFixture::copy(MigratedFixture::MIGRATED, GoFixture::OLD_MARKERS);
    BackendServer::discover(project.path()).expect("migrated controller");
}

#[test]
fn go_migrated_inline_parameter_markers_are_discovered() {
    let project = MigratedFixture::copy(MigratedFixture::MIGRATED, GoFixture::INLINE_PARAMETERS);
    BackendServer::discover(project.path()).expect("migrated parameters");
}

#[test]
fn go_migrated_multi_line_and_grouped_markers_are_discovered() {
    let project = MigratedFixture::copy(MigratedFixture::MIGRATED, GoFixture::GROUPED_MARKERS);
    BackendServer::discover(project.path()).expect("migrated grouped markers");
}
