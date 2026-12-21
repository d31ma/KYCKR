use super::outgoing_hosts_answer::OutgoingHostsAnswer;
use serde_json::json;

#[test]
fn the_log_line_names_the_caller_from_the_identity() {
    let user = json!({ "user": "ops-admin", "roles": ["Admin"] });
    assert_eq!(OutgoingHostsAnswer::caller(Some(&user)), "ops-admin");
    let id = json!({ "id": "u-7", "roles": ["Admin"] });
    assert_eq!(OutgoingHostsAnswer::caller(Some(&id)), "u-7");
    let name = json!({ "name": "Ada", "roles": ["Admin"] });
    assert_eq!(OutgoingHostsAnswer::caller(Some(&name)), "Ada");
}

#[test]
fn the_log_line_never_copies_other_identity_fields() {
    let secret = json!({ "token": "secret-value", "roles": ["Admin"] });
    let caller = OutgoingHostsAnswer::caller(Some(&secret));
    assert!(!caller.contains("secret-value"), "{caller}");
    assert_eq!(caller, OutgoingHostsAnswer::caller(None));
}
