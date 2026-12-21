use super::outgoing_hosts_route::OutgoingHostsRoute;
use std::path::Path;

const KY2220: &str = "digits: [50, 50, 50, 48]";

fn settings(runtime: &str) -> String {
    format!(r#"{{"yon":{{"outgoing":{{"runtime":{runtime}}}}}}}"#)
}

fn allowed(groups: &[&str]) -> Vec<String> {
    groups.iter().map(|group| (*group).to_owned()).collect()
}

fn code(result: Result<(), crate::Failure>) -> String {
    format!("{:?}", result.expect_err("start must be refused"))
}

#[test]
fn without_a_runtime_group_the_start_works_as_today() {
    let root = tempfile::tempdir().expect("root");
    OutgoingHostsRoute::check(None, &allowed(&[]), root.path()).expect("no settings");
    let text = r#"{"yon":{"outgoing":{"hosts":["api.example.com"]}}}"#;
    OutgoingHostsRoute::check(Some(text), &allowed(&[]), root.path()).expect("no group");
}

#[test]
fn a_declared_group_without_the_operator_flag_stops_the_start() {
    let root = tempfile::tempdir().expect("root");
    let text = settings(r#"{"buckets":{}}"#);
    let failure = code(OutgoingHostsRoute::check(
        Some(&text),
        &allowed(&[]),
        root.path(),
    ));
    assert!(failure.contains(KY2220), "{failure}");
    assert!(failure.contains("--allow-runtime-hosts"), "{failure}");
}

#[test]
fn a_flag_for_another_group_does_not_allow_the_declared_group() {
    let root = tempfile::tempdir().expect("root");
    let text = settings(r#"{"buckets":{}}"#);
    let failure = code(OutgoingHostsRoute::check(
        Some(&text),
        &allowed(&["mirrors"]),
        root.path(),
    ));
    assert!(failure.contains("buckets"), "{failure}");
}

#[test]
fn a_declared_group_allowed_by_the_operator_starts() {
    let root = tempfile::tempdir().expect("root");
    let text = settings(r#"{"buckets":{"ports":[443,9000],"most":4}}"#);
    OutgoingHostsRoute::check(Some(&text), &allowed(&["buckets"]), root.path()).expect("allowed");
}

#[test]
fn a_wrong_group_setting_stops_the_start() {
    let root = tempfile::tempdir().expect("root");
    for runtime in [
        r#"{"buckets":{"ports":[0]}}"#,
        r#"{"buckets":{"most":0}}"#,
        r#"{"buckets":{"unknown":true}}"#,
        r#"{"buckets":{"networks":["169.254.0.0/16"]}}"#,
        r#"{"Buckets":{}}"#,
        "[]",
    ] {
        let text = settings(runtime);
        let failure = code(OutgoingHostsRoute::check(
            Some(&text),
            &allowed(&["buckets", "Buckets"]),
            root.path(),
        ));
        assert!(failure.contains(KY2220), "{runtime}: {failure}");
    }
}

#[test]
fn a_saved_list_is_checked_again_at_start() {
    let root = tempfile::tempdir().expect("root");
    let folder = root.path().join("data/outgoing");
    std::fs::create_dir_all(&folder).expect("folder");
    write_list(&folder, r#"[["files.example.com",443]]"#);
    let text = settings(r#"{"buckets":{}}"#);
    OutgoingHostsRoute::check(Some(&text), &allowed(&["buckets"]), root.path()).expect("good list");
    for bad in [
        r#"[["127.0.0.1",443]]"#,
        r#"[["localhost",443]]"#,
        r#"[["*.example.com",443]]"#,
        r#"[["files.example.com",22]]"#,
        "not json",
    ] {
        write_list(&folder, bad);
        let failure = code(OutgoingHostsRoute::check(
            Some(&text),
            &allowed(&["buckets"]),
            root.path(),
        ));
        assert!(failure.contains(KY2220), "{bad}: {failure}");
    }
}

#[test]
fn a_private_address_in_a_saved_list_needs_a_named_network() {
    let root = tempfile::tempdir().expect("root");
    let folder = root.path().join("data/outgoing");
    std::fs::create_dir_all(&folder).expect("folder");
    write_list(&folder, r#"[["10.1.2.3",443]]"#);
    let closed = settings(r#"{"buckets":{}}"#);
    let failure = code(OutgoingHostsRoute::check(
        Some(&closed),
        &allowed(&["buckets"]),
        root.path(),
    ));
    assert!(failure.contains(KY2220), "{failure}");
    let named = settings(r#"{"buckets":{"networks":["10.0.0.0/8"]}}"#);
    OutgoingHostsRoute::check(Some(&named), &allowed(&["buckets"]), root.path())
        .expect("named network");
}

fn write_list(folder: &Path, text: &str) {
    std::fs::write(folder.join("buckets.json"), text).expect("list");
}
