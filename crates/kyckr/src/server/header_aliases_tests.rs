use super::header_aliases::HeaderAliases;

#[test]
fn an_underscore_form_of_a_forwarding_name_is_an_alias() {
    assert!(HeaderAliases::is_alias("x_real_ip"));
    assert!(HeaderAliases::is_alias("x-real_ip"));
    assert!(HeaderAliases::is_alias("x_forwarded_for"));
}

#[test]
fn a_forwarding_name_itself_is_no_alias() {
    assert!(!HeaderAliases::is_alias("x-real-ip"));
    assert!(!HeaderAliases::is_alias("forwarded"));
}

#[test]
fn another_name_with_an_underscore_is_no_alias() {
    assert!(!HeaderAliases::is_alias("x_request_name"));
}
