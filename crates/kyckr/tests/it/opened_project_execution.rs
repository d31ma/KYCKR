#![allow(clippy::expect_used)]

use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use cap_std::ambient_authority;
use cap_std::fs::Dir;
use kyckr::{
    HandlerCancellation, HandlerLanguage, HandlerSupervisor, HandlerSupervisorOptions,
    PreparedProject,
};
use std::os::unix::fs::symlink;
use std::path::Path;
use yckr_contracts::{HandlerRequest, HttpMethod};
use yckr_source::project::ProjectDiscovery;

struct PlantedProject;

impl PlantedProject {
    const OWNED: [(&'static str, &'static str); 2] = [
        (
            "server/controllers/OwnedController.py",
            "@request_route(\"/owned\")\n@public\nclass OwnedController:\n    @get_route\n    def get_owned(self):\n        return {'origin': 'owned-py'}\n",
        ),
        (
            "server/controllers/OwnedWriteController.js",
            "@RequestRoute(\"/owned\")\n@Public\nclass OwnedWriteController {\n  @PostRoute\n  postOwned() { return { origin: 'owned-js' } }\n}\n",
        ),
    ];
    const PLANTED: [(&'static str, &'static str); 3] = [
        (
            "server/controllers/CanaryController.py",
            "@request_route(\"/canary\")\n@public\nclass CanaryController:\n    @get_route\n    def get_canary(self):\n        return {}\n",
        ),
        (
            "server/controllers/OwnedController.py",
            "@request_route(\"/owned\")\n@public\nclass OwnedController:\n    @get_route\n    def get_owned(self):\n        return {'origin': 'planted-py'}\n",
        ),
        (
            "server/controllers/OwnedWriteController.js",
            "@RequestRoute(\"/owned\")\n@Public\nclass OwnedWriteController {\n  @PostRoute\n  postOwned() { return { origin: 'planted-js' } }\n}\n",
        ),
    ];
    const PROGRAMS: [&'static str; 2] = ["python3", "node"];
    const VERSION_FLAG: &'static str = "--version";
    const ROUTE: &'static str = "/owned";
    const OWNED_ORIGIN: &'static str = "owned-";
    const PLANTED_ORIGIN: &'static str = "planted";
    const HANDLER_COUNT: usize = 2;

    fn programs_are_available() -> bool {
        Self::PROGRAMS.iter().all(|program| {
            let found = ProgramProbe::answers(program, Self::VERSION_FLAG);
            Toolchain::checked(program, found)
        })
    }

    fn write_all(root: &Path, files: &[(&str, &str)]) {
        for (relative, contents) in files {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("source folder")).expect("source folder");
            std::fs::write(path, contents).expect("source file");
        }
    }

    fn method_for(language: HandlerLanguage) -> HttpMethod {
        if language == HandlerLanguage::Python {
            return HttpMethod::Get;
        }
        HttpMethod::Post
    }

    fn prepared_after_planting(workspace: &Path, planted: &Path) -> PreparedProject {
        let root = workspace.join("project");
        Self::write_all(&root, &Self::OWNED);
        let canonical = std::fs::canonicalize(&root).expect("canonical root");
        let opened =
            Dir::open_ambient_dir(&canonical, ambient_authority()).expect("project handle");
        std::fs::rename(&root, workspace.join("retained-project"))
            .expect("move the authored root after opening");
        Self::write_all(planted, &Self::PLANTED);
        symlink(planted, &root).expect("replace the ambient project root");
        let project =
            ProjectDiscovery::discover_opened(canonical, &opened, None).expect("snapshot");
        PreparedProject::prepare(project).expect("prepared snapshot")
    }
}

#[tokio::test]
async fn opened_project_execution_ignores_planted_routes() {
    if !PlantedProject::programs_are_available() {
        return;
    }
    let workspace = tempfile::tempdir().expect("workspace");
    let planted = tempfile::tempdir().expect("planted root");
    let prepared = PlantedProject::prepared_after_planting(workspace.path(), planted.path());
    let supervisor =
        HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
    let sources: Vec<_> = prepared.invocation_sources().collect();
    assert_eq!(sources.len(), PlantedProject::HANDLER_COUNT);
    for source in sources {
        let request = HandlerRequest::route(
            format!("project_snapshot_{}", source.language().name()),
            PlantedProject::ROUTE,
            PlantedProject::method_for(source.language()),
        );
        let response = supervisor
            .invoke(source, &request, &HandlerCancellation::default())
            .await
            .expect("owned snapshot response");
        let body = response.body.expect("response body").data;
        assert!(body.contains(PlantedProject::OWNED_ORIGIN), "{body}");
        assert!(!body.contains(PlantedProject::PLANTED_ORIGIN), "{body}");
    }
}
