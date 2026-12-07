#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use std::fs;

fn project() -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("project");
    fs::create_dir_all(root.path().join("server")).expect("server");
    root
}

#[test]
fn server_configuration_at_the_project_root_names_where_it_moved() {
    for (name, destination) in [
        ("application.json", "server/application.json"),
        (
            "application-production.json",
            "server/application.<profile>.json",
        ),
    ] {
        let root = project();
        fs::write(root.path().join(name), r#"{"name":"Catalog"}"#).expect("legacy file");
        let error = BackendServer::discover(root.path()).expect_err(name);
        assert!(
            error
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.message.contains(destination)),
            "{name}: {error:?}"
        );
    }
}
