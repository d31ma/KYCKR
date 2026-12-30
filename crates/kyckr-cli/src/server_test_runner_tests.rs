use super::ServerTestRunner;
use yckr_cli::CliFailure;

#[test]
fn a_unit_that_does_not_answer_has_the_plain_request_id() {
    let failure = CliFailure::create(1002, "No answer.", "Run the unit again.");
    let response = ServerTestRunner::unit_did_not_answer(&failure);
    assert_eq!(response.request_id, "server-test");
}
