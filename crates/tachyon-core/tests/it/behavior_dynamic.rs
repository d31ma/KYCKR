#![allow(clippy::expect_used)]
use tachyon_core::{
    HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
};
use yckr_contracts::{HandlerRequest, HttpMethod};

use crate::support::authored_behaviors;

#[tokio::test]
async fn python_php_and_ruby_execute_all_shared_annotations() {
    for (extension, runtime, authorizations) in [
        ("py", "python3", 15),
        ("php", "php-cgi", 15),
        ("rb", "ruby", 15),
    ] {
        if std::process::Command::new(runtime)
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!(
                "skipping {extension}: {runtime} is unavailable; required polyglot CI preflights every runtime"
            );
            continue;
        }
        assert_shared_annotations(extension, authorizations).await;
    }
}

async fn assert_shared_annotations(extension: &str, authorizations: u64) {
    let project = tempfile::tempdir().expect("project");
    let path = format!("server/controllers/ProductsController.{extension}");
    authored_behaviors::write(project.path(), extension, "server", extension);
    let source = HandlerSource::discover(project.path(), &path).expect("discovery");
    let supervisor =
        HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
    let response = supervisor
        .invoke(
            &source,
            &HandlerRequest::route("polyglot_behavior", "/products", HttpMethod::Get),
            &HandlerCancellation::default(),
        )
        .await
        .expect("invocation");
    assert!(
        response.error.is_none(),
        "{extension}: {:?}",
        response.error
    );
    let result: serde_json::Value =
        serde_json::from_str(&response.body.expect("body").data).expect("JSON");
    assert_eq!(result["first"], result["cached"], "{extension}");
    assert_eq!(result["fresh"]["calls"], 2, "{extension}");
    assert_eq!(result["first"]["page"]["offset"], 10, "{extension}");
    assert_eq!(result["remote"]["path"], "/products", "{extension}");
    assert_eq!(result["saved"]["operation"], "save", "{extension}");
    assert_eq!(result["found"]["table"], "products", "{extension}");
    assert_eq!(result["deleted"]["operation"], "delete", "{extension}");
    assert_eq!(result["cancelled"], true, "{extension}");
    assert_eq!(result["authorizations"], authorizations, "{extension}");
}
