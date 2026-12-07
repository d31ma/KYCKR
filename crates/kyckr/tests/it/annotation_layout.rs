#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use std::{fs, path::Path};
use yckr_contracts::{HandlerRequest, HttpMethod};

fn write_shared_roles(root: &Path) {
    write(
        root,
        "server/services/OrdersService.js",
        "@Service\nclass OrdersService { total() { return 7; } }",
    );
    write(
        root,
        "server/delegates/AuditDelegate.js",
        "@Delegate\nclass AuditDelegate { stamp(value) { return value + 1; } }",
    );
    for (route, controller) in [
        ("orders", "OrdersController"),
        ("products", "ProductsController"),
    ] {
        write(
            root,
            &format!("server/controllers/{controller}.js"),
            &format!(
                "@RequestRoute(\"/{route}\")\n@Public\n@NeedsAll()\nclass {controller} {{\n ordersService;\n auditDelegate;\n @GetRoute\n get() {{ return {{total:this.auditDelegate.stamp(this.ordersService.total())}}; }}\n}}"
            ),
        );
    }
}

fn write(root: &Path, relative: &str, source: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(path, source).expect("source");
}

fn node_available() -> bool {
    let found = crate::support::program_probe::ProgramProbe::answers("node", "--version");
    crate::support::toolchain::Toolchain::checked("node", found)
}

#[test]
fn inline_roles_fail_before_runtime_selection() {
    let root = tempfile::tempdir().expect("project");
    write(
        root.path(),
        "server/workers/money.js",
        "@RequestRoute(\"/money\")\n@Public\nclass MoneyController {\n  @GetRoute\n  getMoney() { return 42; }\n}",
    );
    let failure = HandlerSource::discover(root.path(), "server/workers/money.js")
        .expect_err("role files are mandatory");
    assert!(failure.to_string().contains("MoneyController"), "{failure}");
}

#[tokio::test]
async fn discovered_roles_preserve_handler_routing_and_captured_execution() {
    if !node_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    write(
        root.path(),
        "server/services/MoneyService.js",
        "@Service\nclass MoneyService { amount() { return 42; } }",
    );
    write(
        root.path(),
        "server/controllers/MoneyController.js",
        "@RequestRoute(\"/money\")\n@Public\n@NeedsAll()\nclass MoneyController {\n static otherService;\n _offset = 0;\n moneyService;\n @GetRoute\n getMoney() { return {amount:this.moneyService.amount() + this._offset}; }\n }",
    );
    let project = BackendServer::discover(root.path()).expect("discovered roles");
    assert_eq!(project.route_graph().routes().len(), 1);
    assert_eq!(project.route_graph().routes()[0].route(), "/money");
    let source = HandlerSource::discover(root.path(), "server/controllers/MoneyController.js")
        .expect("capture handler");
    write(
        root.path(),
        "server/services/MoneyService.js",
        "throw new Error('reopened module');",
    );
    let supervisor =
        HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
    let response = supervisor
        .invoke(
            &source,
            &HandlerRequest::route("module_layout_1", "/money", HttpMethod::Get),
            &HandlerCancellation::default(),
        )
        .await
        .expect("captured invocation");
    assert!(response.error.is_none(), "{:?}", response.error);
    let body: serde_json::Value =
        serde_json::from_str(&response.body.expect("body").data).expect("JSON");
    assert_eq!(body, serde_json::json!({"amount":42}));
}

fn throw_when_loaded(source: &str, class_opening: &str) -> String {
    let throwing_opening = format!(
        "{class_opening}\n static loaded = (() => {{ throw new Error('discovery executed {class_opening}'); }})();"
    );
    assert!(source.contains(class_opening), "{source}");
    source.replace(class_opening, &throwing_opening)
}

#[test]
fn required_args_dependencies_are_validated_before_application_execution() {
    for (service, controller, expected) in [
        (
            "@Service\nclass MoneyService {}",
            "@RequestRoute(\"/money\")\n@Public\n@NeedsAll()\nclass MoneyController {\n missingService;\n @GetRoute\n getMoney() { return 42; }\n}",
            "needs field 'missingService'",
        ),
        (
            "@Service\n@NeedsAll()\nclass MoneyService {\n moneyService;\n}",
            "@RequestRoute(\"/money\")\n@Public\n@NeedsAll()\nclass MoneyController {\n moneyService;\n @GetRoute\n getMoney() { return 42; }\n}",
            "cycle",
        ),
        (
            "@Service\nclass MoneyService {}",
            "@RequestRoute(\"/money\")\n@Public\n@NeedsAll()\nclass MoneyController {\n moneyService;\n constructor() {}\n @GetRoute\n getMoney() { return 42; }\n}",
            "builds this class for you",
        ),
        (
            "@Service\n@Lifetime('request')\nclass MoneyService {}",
            "@RequestRoute(\"/money\")\n@Public\n@Lifetime('singleton')\n@NeedsAll()\nclass MoneyController {\n moneyService;\n @GetRoute\n getMoney() { return 42; }\n}",
            "captures request-scoped",
        ),
    ] {
        let root = tempfile::tempdir().expect("project");
        write(
            root.path(),
            "server/services/MoneyService.js",
            &throw_when_loaded(service, "class MoneyService {"),
        );
        write(
            root.path(),
            "server/controllers/MoneyController.js",
            &throw_when_loaded(controller, "class MoneyController {"),
        );
        let failure = HandlerSource::discover(root.path(), "server/controllers/MoneyController.js")
            .expect_err("invalid inferred dependency graph must fail discovery");
        assert!(failure.to_string().contains(expected), "{failure}");
        assert!(
            !failure.to_string().contains("discovery executed"),
            "{failure}"
        );
        assert!(!root.path().join("dist").exists());
    }
}

#[test]
fn a_role_beside_a_controller_names_its_shared_destination() {
    let root = tempfile::tempdir().expect("project");
    write(
        root.path(),
        "server/controllers/services/OrdersService.js",
        "@Service\nclass OrdersService { total() { return 1; } }",
    );
    let failure = BackendServer::discover(root.path()).expect_err("route-side role");
    let rendered = failure.to_string();
    assert!(rendered.contains("YC1310"), "{rendered}");
    assert!(
        rendered
            .contains("@Service type 'OrdersService' sits outside its realm's shared role folder"),
        "{rendered}"
    );
    assert!(
        rendered.contains("server/services/OrdersService.js"),
        "{rendered}"
    );
}

#[tokio::test]
async fn shared_yon_roles_compose_into_every_controller() {
    if !node_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    write_shared_roles(root.path());
    let project = BackendServer::discover(root.path()).expect("shared roles");
    assert_eq!(project.route_graph().routes().len(), 2);
    let supervisor =
        HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
    for (index, (route, controller)) in [
        ("/orders", "OrdersController"),
        ("/products", "ProductsController"),
    ]
    .into_iter()
    .enumerate()
    {
        let entry = format!("server/controllers/{controller}.js");
        let source = HandlerSource::discover(root.path(), &entry).expect("capture handler");
        let response = supervisor
            .invoke(
                &source,
                &HandlerRequest::route(format!("shared_roles_{index}"), route, HttpMethod::Get),
                &HandlerCancellation::default(),
            )
            .await
            .expect("captured invocation");
        assert!(response.error.is_none(), "{route}: {:?}", response.error);
        let body: serde_json::Value =
            serde_json::from_str(&response.body.expect("body").data).expect("JSON");
        assert_eq!(body, serde_json::json!({"total":8}), "{route}");
    }
}
