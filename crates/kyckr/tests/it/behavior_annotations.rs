#![allow(clippy::expect_used)]

use crate::support::authored_behaviors;
use crate::support::backend_server::BackendServer;
use crate::support::behavior_layout;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use std::path::Path;
use yckr_contracts::{HandlerRequest, HttpMethod};

fn write(root: &Path, relative: &str, source: &str) {
    behavior_layout::write(root, relative, source);
}

fn runtime_available(extension: &str) -> bool {
    let program = if extension == "ts" { "bun" } else { "node" };
    let found = crate::support::program_probe::ProgramProbe::answers(program, "--version");
    crate::support::toolchain::Toolchain::checked(program, found)
}

#[tokio::test]
async fn shared_behaviors_execute_in_direct_and_injected_yon_js_and_ts() {
    for extension in ["js", "ts"] {
        if !runtime_available(extension) {
            continue;
        }
        for annotated in [false, true] {
            assert_yon_behaviors(extension, annotated).await;
        }
    }
}

#[tokio::test]
async fn plain_controllers_run_in_yon_js_and_ts() {
    for (extension, entry) in [
        (
            "js",
            "@RequestRoute(\"/products\")\n@Public\nexport class ProductsController {\n@GetRoute\nasync getProducts(request) { return { plain: true, method: request.method }; } }",
        ),
        (
            "ts",
            "@RequestRoute(\"/products\")\n@Public\nexport class ProductsController {\n@GetRoute\nasync getProducts(request: { method: string }) { return { plain: true, method: request.method }; } }",
        ),
    ] {
        if !runtime_available(extension) {
            continue;
        }
        let root = tempfile::tempdir().expect("project");
        let relative = format!("server/controllers/ProductsController.{extension}");
        write(root.path(), &relative, entry);
        let body = invoke_products(root.path(), &relative, extension).await;
        assert_eq!(
            body,
            serde_json::json!({"plain": true, "method": "GET"}),
            "{extension}"
        );
    }
}

async fn assert_yon_behaviors(extension: &str, annotated: bool) {
    let root = tempfile::tempdir().expect("project");
    let relative = format!("server/controllers/ProductsController.{extension}");
    authored_behaviors::write(root.path(), "js", "server", extension);
    let entry = if annotated {
        "\n@Service()\nclass Counter { value = 42; }\n@Service()\n@NeedsAll\n@Needs(Counter)\nclass ServiceWithGeneratedConstructor {\n counter;\n}\n@RequestRoute(\"/products\")\n@Public\n@Needs(ServiceWithGeneratedConstructor)\nclass ProductsController {\n constructor(service) { this.service = service; }\n @GetRoute\n async getProducts() { this.#requireInjected(); return BehaviorChecksDelegate.exerciseBehaviors(new AbortController().signal); }\n #requireInjected() { if (this.service.counter.value !== 42) throw new Error('constructor injection failed'); }\n }"
    } else {
        "\n@RequestRoute(\"/products\")\n@Public\nclass ProductsController {\n@GetRoute\nasync getProducts() { return BehaviorChecksDelegate.exerciseBehaviors(new AbortController().signal); } }"
    };
    write(root.path(), &relative, entry);
    let body = invoke_products(root.path(), &relative, extension).await;
    assert_behavior_results(&body);
}

async fn invoke_products(root: &Path, relative: &str, extension: &str) -> serde_json::Value {
    let source = HandlerSource::discover(root, relative).expect("discovery");
    let mut options = HandlerSupervisorOptions::default();
    if extension == "ts" {
        options.runtimes.javascript = "bun".into();
    }
    let supervisor = HandlerSupervisor::new(options).expect("supervisor");
    let response = supervisor
        .invoke(
            &source,
            &HandlerRequest::route("behavior_1", "/products", HttpMethod::Get),
            &HandlerCancellation::default(),
        )
        .await
        .expect("invocation");
    assert!(
        response.error.is_none(),
        "{extension}: {:?}",
        response.error
    );
    serde_json::from_str(&response.body.expect("body").data).expect("JSON")
}

fn assert_behavior_results(body: &serde_json::Value) {
    assert_eq!(body["first"], body["cached"]);
    assert_eq!(body["fresh"]["calls"], 2);
    assert_eq!(body["page"]["offset"], 10);
    assert_eq!(body["remote"]["path"], "/products");
    assert_eq!(body["declared"]["query"]["page"], 2);
    assert_eq!(body["declared"]["headers"]["X-Tenant"], "acme");
    assert_eq!(body["saved"]["operation"], "save");
    assert_eq!(body["found"]["table"], "products");
    assert_eq!(body["deleted"]["operation"], "delete");
    assert_configuration_results(body);
    assert_validation_results(body);
}

fn assert_configuration_results(body: &serde_json::Value) {
    assert_eq!(
        body["configuration"]["settings"],
        serde_json::json!({"label":"Products","enabled":true,"limit":12,"ratio":1.5})
    );
    assert_eq!(body["configuration"]["inactive"], "inactive-configuration");
    assert_eq!(
        body["configuration"]["selectionErrors"],
        serde_json::json!(["inactive-configuration", "inactive-configuration"])
    );
    assert_eq!(
        body["configuration"]["propertyError"],
        "configuration-properties"
    );
    assert_eq!(body["configuration"]["calls"], 1);
}

fn assert_validation_results(body: &serde_json::Value) {
    assert_eq!(
        body["validation"]["input"],
        serde_json::json!({"id":7,"name":"é","price":5,"extra":true,"validated":true})
    );
    assert_eq!(
        body["validation"]["constraintPaths"],
        serde_json::json!(["id.notNull", "name.size", "price.min", "price.max"])
    );
    assert_eq!(body["validation"]["path"], "name.notBlank");
    assert_eq!(body["validation"]["calls"], 1);
    assert_eq!(body["validation"]["copyPreserved"], true);
}

#[test]
fn an_import_from_the_behaviors_module_is_refused_in_yon() {
    let import = "import { Service } from 'tachyon:behaviors';\n";
    let root = tempfile::tempdir().expect("project");
    let controller = format!(
        "{import}@RequestRoute(\"/products\")\nexport class ProductsController {{\n@GetRoute\ngetProducts() {{ return {{}}; }}\n}}"
    );
    let relative = "server/controllers/ProductsController.js";
    write(root.path(), relative, &controller);
    let failure = BackendServer::discover(root.path())
        .map(|_| ())
        .and_then(|()| HandlerSource::discover(root.path(), relative).map(|_| ()))
        .expect_err("the Yon import is refused")
        .to_string();
    assert!(failure.contains("YC1308"), "{failure}");
    assert!(
        failure.contains("server/controllers/ProductsController.js:1: yckr annotations"),
        "{failure}"
    );
}
