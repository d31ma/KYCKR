use super::{BuiltInError, TestUnitBuiltInErrors};
use std::collections::BTreeSet;

fn found(contents: &str) -> Option<&'static str> {
    let own_types = BTreeSet::from([String::from("UnexpectedError")]);
    TestUnitBuiltInErrors::handled_built_in(contents, &own_types).map(BuiltInError::name)
}

#[test]
fn an_app_type_that_the_handler_only_uses_is_not_the_built_in_one() {
    for contents in [
        "@HandlesError\nint unexpected(Exception failure) {\n return new UnexpectedError().number();\n}",
        "import { UnexpectedError } from '../shared/UnexpectedError.js'\n/** @param {Error} error */\n@HandlesError\nunexpected(error) { return new UnexpectedError() }",
        "@handles_error\ndef unexpected(self, error: Exception) -> int:\n    return UnexpectedError().number()",
        "# @param error [StandardError]\n#[HandlesError]\ndef unexpected(error)\n  UnexpectedError.new.number\nend",
        "# @param error [StandardError]\r\n#[HandlesError]\r\ndef unexpected(error)\r\n  UnexpectedError.new\r\nend",
    ] {
        assert_eq!(found(contents), None, "{contents}");
    }
}

#[test]
fn an_app_type_that_the_handler_takes_is_the_built_in_one_as_in_serve() {
    for contents in [
        "@HandlesError\nint unexpected(UnexpectedError failure) {",
        "@HandlesError(UnexpectedError)\nint unexpected(Exception failure) {",
        "/** @param {UnexpectedError} error */\n@HandlesError\nunexpected(error) {",
        "@handles_error\ndef unexpected(self, error: UnexpectedError) -> int:",
        "# @param error [UnexpectedError]\n#[HandlesError]\ndef unexpected(error)\n  7\nend",
        "#[HandlesError]\nfn unexpected(&self, error: &UnexpectedError) -> i32 {",
    ] {
        assert_eq!(found(contents), Some("UnexpectedError"), "{contents}");
    }
}

#[test]
fn a_built_in_type_beside_an_app_type_is_still_found() {
    let contents = "@HandlesError\nint unexpected(Exception failure) { new UnexpectedError(); }\n@HandlesError\nint signIn(NotSignedIn failure) {";
    assert_eq!(found(contents), Some("NotSignedIn"));
}

#[test]
fn a_file_without_an_error_method_names_no_built_in_type() {
    assert_eq!(
        found("/** @param {NotSignedIn} error */ show(error) {}"),
        None
    );
}
