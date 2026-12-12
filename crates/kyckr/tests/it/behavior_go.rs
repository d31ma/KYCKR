#![allow(clippy::expect_used)]

use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use std::path::Path;
use yckr_contracts::{HandlerRequest, HttpMethod};

use crate::support::authored_behaviors;
use crate::support::behavior_layout;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;

struct GoBehaviors;

impl GoBehaviors {
    const GO: &'static str = "go";
    const VERSION_FLAG: &'static str = "version";
    const SERVER: &'static str = "server";
    const CONTROLLER: &'static str = "server/controllers/ProductsController.go";
    const PRODUCTS: &'static str = "/products";
    const INJECTION: [(&'static str, &'static str); 2] = [
        (
            "server/services/CounterService.go",
            "// @yon::Service()\ntype CounterService struct {\n\tvalue int\n}\n\nfunc (counter *CounterService) Value() int { return 42 }\n",
        ),
        (
            Self::CONTROLLER,
            "// @RequestRoute(\"/products\")\n// @Public\n// @NeedsAll\n// @yon::Needs(CounterService)\ntype ProductsController struct {\n\tcounter *CounterService\n}\n\n// @GetRoute\nfunc (controller *ProductsController) GetProducts() (any, error) {\n\treturn controller.checkedProducts(controller.counter.Value())\n}\n\nfunc (controller *ProductsController) checkedProducts(value int) (any, error) {\n\tif value != controller.expectedCount() {\n\t\treturn map[string]any{\"error\": \"injection\"}, nil\n\t}\n\treturn CatalogChecksDelegate{}.Exercise()\n}\n\nfunc (ProductsController) expectedCount() int { return 42 }\n",
        ),
    ];
    const WORKER: &'static str = "server/workers/beat.go";
    const SCHEDULED_WORKER: [(&'static str, &'static str); 2] = [
        (
            Self::WORKER,
            "// @Schedule({\"fixedDelaySeconds\":30})\ntype Handler struct{}\n\nfunc (Handler) POST() any {\n\tvar _ error = BeatSkipped{}\n\treturn map[string]any{\"beat\": true}\n}\n",
        ),
        (
            "server/errors/BeatSkipped.go",
            "type BeatSkipped struct{}\n\nfunc (failure BeatSkipped) Error() string {\n\treturn \"beat skipped\"\n}\n",
        ),
    ];

    fn go_is_ready() -> bool {
        let found = ProgramProbe::answers(Self::GO, Self::VERSION_FLAG);
        let ready = Toolchain::checked(Self::GO, found);
        if !ready {
            eprintln!("skipping: go is unavailable");
        }
        ready
    }

    fn write_all(root: &Path, files: &[(&str, &str)]) {
        for (relative, source) in files {
            behavior_layout::write(root, relative, source);
        }
    }

    fn write_authored(root: &Path) {
        authored_behaviors::write(root, Self::GO, Self::SERVER, Self::GO);
    }

    async fn data(root: &Path, relative: &str, request: &HandlerRequest) -> String {
        let source = HandlerSource::discover(root, relative).expect("discovery");
        let supervisor =
            HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
        let response = supervisor
            .invoke(&source, request, &HandlerCancellation::default())
            .await
            .expect("invocation");
        assert!(response.error.is_none(), "{:?}", response.error);
        response.body.expect("body").data
    }

    async fn products(root: &Path) -> serde_json::Value {
        let request = HandlerRequest::route("go_behaviors", Self::PRODUCTS, HttpMethod::Get);
        let data = Self::data(root, Self::CONTROLLER, &request).await;
        serde_json::from_str(&data).expect("JSON")
    }
}

#[tokio::test]
async fn all_go_behavior_annotations_execute() {
    if !GoBehaviors::go_is_ready() {
        return;
    }
    let project = tempfile::tempdir().expect("project");
    GoBehaviors::write_authored(project.path());
    let body = GoBehaviors::products(project.path()).await;
    assert_eq!(body["first"], body["cached"], "{body}");
    assert_eq!(body["first"]["page"]["offset"], 10, "{body}");
    assert_eq!(body["fresh"]["calls"], 2, "{body}");
    assert_eq!(body["remote"], GoBehaviors::PRODUCTS, "{body}");
    assert_eq!(body["saved"]["operation"], "save", "{body}");
    assert_eq!(body["found"]["table"], "products", "{body}");
    assert_eq!(body["deleted"]["operation"], "delete", "{body}");
}

#[tokio::test]
async fn go_behaviors_compose_with_yon_injection() {
    if !GoBehaviors::go_is_ready() {
        return;
    }
    let project = tempfile::tempdir().expect("project");
    GoBehaviors::write_authored(project.path());
    GoBehaviors::write_all(project.path(), &GoBehaviors::INJECTION);
    let body = GoBehaviors::products(project.path()).await;
    assert_eq!(body["first"], body["cached"], "{body}");
    assert_eq!(body["remote"], GoBehaviors::PRODUCTS, "{body}");
}

#[tokio::test]
async fn a_scheduled_go_worker_runs_without_its_marker_and_uses_server_errors() {
    if !GoBehaviors::go_is_ready() {
        return;
    }
    let project = tempfile::tempdir().expect("project");
    GoBehaviors::write_all(project.path(), &GoBehaviors::SCHEDULED_WORKER);
    let request = HandlerRequest::route("go_worker", "/", HttpMethod::Post);
    let data = GoBehaviors::data(project.path(), GoBehaviors::WORKER, &request).await;
    assert_eq!(data, r#"{"beat":true}"#);
}
