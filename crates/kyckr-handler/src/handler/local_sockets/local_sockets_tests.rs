#![allow(clippy::expect_used)]

use super::LocalSockets;
use crate::{ApplicationConfig, Failure, HandlerSupervisorOptions};
use serde_json::{Value, json};

struct Declaration;

impl Declaration {
    const INVALID: &'static str = "KY2244";
    const UNDECLARED: &'static str = "KY2245";
    const PATH: &'static str = "/run/engine/engine.sock";
    const LONGEST_PATH: usize = 103;
    const LONGEST_NAME: usize = 32;

    fn document(sockets: &Value) -> Value {
        json!({"yon": {"outgoing": {"sockets": sockets}}})
    }

    fn read(sockets: &Value) -> Result<LocalSockets, Failure> {
        LocalSockets::from_document(&Self::document(sockets))
    }

    fn with_path(path: &str) -> Result<LocalSockets, Failure> {
        Self::read(&json!({"engine": {"path": path}}))
    }

    fn with_name(name: &str) -> Result<LocalSockets, Failure> {
        Self::read(&json!({name: {"path": Self::PATH}}))
    }

    fn path_of_length(length: usize) -> String {
        format!("/{}", "a".repeat(length - 1))
    }

    fn code(failure: &Failure) -> String {
        failure.diagnostics()[0].code.to_string()
    }

    fn assert_invalid(result: Result<LocalSockets, Failure>, label: &str) {
        let failure = result.expect_err(label);
        assert_eq!(Self::code(&failure), Self::INVALID, "{label}");
    }

    fn loaded(text: &str) -> ApplicationConfig {
        let root = tempfile::tempdir().expect("project");
        let folder = root.path().join("server");
        std::fs::create_dir(&folder).expect("folder");
        std::fs::write(folder.join("application.json"), text).expect("settings");
        ApplicationConfig::load(root.path()).expect("application")
    }
}

#[cfg(unix)]
#[test]
fn a_declared_socket_is_found_by_its_name() {
    let sockets = Declaration::with_path(Declaration::PATH).expect("declared");
    assert_eq!(sockets.find("engine").expect("found").name(), "engine");
}

#[cfg(unix)]
#[test]
fn an_undeclared_socket_is_refused() {
    let sockets = Declaration::with_path(Declaration::PATH).expect("declared");
    for name in ["other", "Engine", "", Declaration::PATH] {
        let failure = sockets.find(name).expect_err(name);
        assert_eq!(Declaration::code(&failure), Declaration::UNDECLARED);
    }
}

#[test]
fn without_a_declaration_every_name_is_refused() {
    for document in [Value::Null, Declaration::document(&json!({}))] {
        let sockets = LocalSockets::from_document(&document).expect("no socket");
        let failure = sockets.find("engine").expect_err("refused");
        assert_eq!(Declaration::code(&failure), Declaration::UNDECLARED);
    }
}

#[test]
fn a_declaration_with_a_wrong_form_is_refused() {
    for sockets in [
        json!("/run/engine.sock"),
        json!(["/run/engine.sock"]),
        json!(null),
        json!({"engine": "/run/engine.sock"}),
        json!({"engine": {}}),
        json!({"engine": {"path": 7}}),
        json!({"engine": {"path": "/run/engine.sock", "mode": "stream"}}),
        json!({"engine": {"path": "/run/a.sock"}, "second": {"path": "/run/b.sock"}}),
    ] {
        Declaration::assert_invalid(Declaration::read(&sockets), &sockets.to_string());
    }
}

#[test]
fn a_name_with_other_characters_is_refused() {
    let long = "a".repeat(Declaration::LONGEST_NAME + 1);
    for name in ["", "Engine", "my-engine", "my_engine", "a.b", "a/b", &long] {
        Declaration::assert_invalid(Declaration::with_name(name), name);
    }
}

#[test]
fn a_path_that_is_not_plain_and_absolute_is_refused() {
    let long = Declaration::path_of_length(Declaration::LONGEST_PATH + 1);
    for path in [
        "",
        "/",
        "engine.sock",
        "./engine.sock",
        "~/engine.sock",
        "/run/../engine.sock",
        "/run/./engine.sock",
        "/run//engine.sock",
        "/run/engine.sock/",
        "/run/engine\n.sock",
        "/run/engine\0.sock",
        &long,
    ] {
        Declaration::assert_invalid(Declaration::with_path(path), path);
    }
}

#[cfg(unix)]
#[test]
fn the_longest_name_and_path_are_accepted() {
    let name = "a".repeat(Declaration::LONGEST_NAME);
    let path = Declaration::path_of_length(Declaration::LONGEST_PATH);
    assert!(Declaration::with_name(&name).is_ok());
    assert!(Declaration::with_path(&path).is_ok());
}

#[test]
fn a_refused_declaration_does_not_show_the_path() {
    let failure = Declaration::with_path("relative/private-place.sock").expect_err("refused");
    assert!(!format!("{failure:?}").contains("private-place"));
}

#[test]
fn a_wrong_declaration_stops_the_start() {
    let application =
        Declaration::loaded(r#"{"outgoing":{"sockets":{"engine":{"path":"engine.sock"}}}}"#);
    let failure = HandlerSupervisorOptions::from_application(application).expect_err("refused");
    assert_eq!(Declaration::code(&failure), Declaration::INVALID);
}

#[cfg(unix)]
#[test]
fn a_right_declaration_reaches_the_options() {
    let application = Declaration::loaded(
        r#"{"outgoing":{"sockets":{"engine":{"path":"/run/engine/engine.sock"}}}}"#,
    );
    let options = HandlerSupervisorOptions::from_application(application).expect("options");
    assert!(options.local_sockets.find("engine").is_ok());
    assert!(options.local_sockets.find("other").is_err());
}

#[cfg(unix)]
#[test]
fn firecracker_isolation_refuses_a_declared_socket() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = tempfile::tempdir().expect("folder");
    let driver = folder.path().join("driver");
    std::fs::write(&driver, "#!/bin/sh\n").expect("driver");
    std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o700)).expect("rights");
    let handlers = json!({"isolation": {"mode": "firecracker", "firecracker": {"driver": driver}}});
    let without = json!({"handlers": handlers});
    let with = json!({
        "handlers": handlers,
        "outgoing": {"sockets": {"engine": {"path": Declaration::PATH}}},
    });
    let accepted = Declaration::loaded(&without.to_string());
    HandlerSupervisorOptions::from_application(accepted).expect("no socket");
    let refused = Declaration::loaded(&with.to_string());
    let failure = HandlerSupervisorOptions::from_application(refused).expect_err("socket");
    assert_eq!(Declaration::code(&failure), Declaration::INVALID);
}

#[test]
fn a_handler_gets_the_name_and_never_the_path() {
    let text = Declaration::document(&json!({"engine": {"path": Declaration::PATH}})).to_string();
    let seen = LocalSockets::without_paths(&text);
    let read: Value = serde_json::from_str(&seen).expect("JSON");
    assert_eq!(read, Declaration::document(&json!({"engine": {}})));
}

#[test]
fn settings_without_a_socket_do_not_change() {
    let text = r#"{"yon":{"rate":0.1,"outgoing":{"hosts":["api.example.com"]}}}"#;
    assert_eq!(LocalSockets::without_paths(text), text);
}

#[cfg(unix)]
mod socket_files {
    use super::Declaration;
    use crate::handler::local_sockets::LocalSocketFile;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;
    use std::path::Path;

    fn text(path: &Path) -> &str {
        path.to_str().expect("UTF-8 path")
    }

    #[test]
    fn a_socket_of_the_same_user_is_accepted() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("e.sock");
        let _listener = UnixListener::bind(&path).expect("socket");
        assert!(Declaration::with_path(text(&path)).is_ok());
    }

    #[test]
    fn a_service_that_is_not_started_yet_is_accepted() {
        let folder = tempfile::tempdir().expect("folder");
        assert!(Declaration::with_path(text(&folder.path().join("e.sock"))).is_ok());
    }

    #[test]
    fn a_path_that_is_not_a_socket_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("plain");
        std::fs::write(&file, "text").expect("file");
        Declaration::assert_invalid(Declaration::with_path(text(&file)), "file");
        Declaration::assert_invalid(Declaration::with_path(text(folder.path())), "folder");
    }

    #[test]
    fn a_socket_of_another_user_is_refused() {
        let user = rustix::process::geteuid().as_raw();
        assert!(LocalSocketFile::check_owner(user, user).is_ok());
        let failure = LocalSocketFile::check_owner(user + 1, user).expect_err("other user");
        assert_eq!(Declaration::code(&failure), Declaration::INVALID);
    }

    #[test]
    fn a_link_to_a_socket_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let real = folder.path().join("e.sock");
        let link = folder.path().join("l.sock");
        let _listener = UnixListener::bind(&real).expect("socket");
        symlink(&real, &link).expect("link");
        Declaration::assert_invalid(Declaration::with_path(text(&link)), "link");
    }
}
