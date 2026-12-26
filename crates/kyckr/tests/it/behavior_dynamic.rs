#![allow(clippy::expect_used)]
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use yckr_contracts::{HandlerRequest, HttpMethod};

use crate::support::authored_behaviors;
use crate::support::branch_rule::BranchRule;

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

#[test]
fn the_old_settings_prefix_form_is_refused_with_yc1308() {
    let project = tempfile::tempdir().expect("project");
    authored_behaviors::write(project.path(), "py", "server", "py");
    let settings = PrefixForm::settings_file(project.path());
    let source = std::fs::read_to_string(&settings).expect("settings source");
    let refused = source.replace(PrefixForm::PATH_FORM, PrefixForm::PREFIX_FORM);
    assert_ne!(refused, source, "the settings fixture uses the path form");
    std::fs::write(&settings, refused).expect("settings source");
    let path = "server/controllers/ProductsController.py";
    let failure = HandlerSource::discover(project.path(), path).expect_err("prefix form");
    let rendered = failure.to_string();
    assert!(rendered.contains("YC1308"), "{rendered}");
    assert!(
        rendered.contains("Settings no longer takes \"prefix\""),
        "{rendered}"
    );
}

struct PrefixForm;

impl PrefixForm {
    const PATH_FORM: &'static str = "@settings({\"path\":\"catalog\"})";
    const PREFIX_FORM: &'static str = "@settings({\"prefix\":\"YON_CATALOG_\"})";

    fn settings_file(root: &std::path::Path) -> std::path::PathBuf {
        let mut pending = vec![root.join("server")];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(&folder).expect("folder") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if text.contains(Self::PATH_FORM) {
                    return path;
                }
            }
        }
        panic!(
            "no settings file with the path form under {}",
            root.display()
        );
    }
}

fn authored_fixture_follows_the_branch_rule(extension: &str) {
    let project = tempfile::tempdir().expect("project");
    authored_behaviors::write(project.path(), extension, "server", extension);
    BranchRule::assert_followed(project.path());
}

#[test]
fn the_authored_ruby_fixture_follows_the_branch_rule() {
    authored_fixture_follows_the_branch_rule("rb");
}

#[test]
fn the_authored_python_fixture_follows_the_branch_rule() {
    authored_fixture_follows_the_branch_rule("py");
}

#[test]
fn the_authored_php_fixture_follows_the_branch_rule() {
    authored_fixture_follows_the_branch_rule("php");
}
