use super::RouteResult;
use crate::route_types::ModelTable;
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerProtocolError, HandlerResponse,
};
use yckr_core::plan::{ErrorResponse, Route};
use yckr_core::shape::Shape;

struct Expected;

impl Expected {
    const ERROR_STATUS: u16 = 500;
    const NOT_JSON: &'static str = "the error answer is not valid JSON";
    const WRONG_SHAPE: &'static str =
        "the error answer does not match a declared error return type";
}

fn route() -> Route {
    Route {
        verb: String::from("GET"),
        method: String::from("getObject"),
        streaming: false,
        socket: None,
        takes_request: false,
        pattern: None,
        status: None,
        parameters: Vec::new(),
        returns: String::new(),
        documentation: String::new(),
        return_shape: Shape::Text,
        error_responses: vec![ErrorResponse {
            error_type: String::from("ObjectMissing"),
            status: Expected::ERROR_STATUS,
            returns: String::new(),
            documentation: String::new(),
            return_shape: Shape::Text,
        }],
        dispatcher: false,
        access: yckr_core::route_access::RouteAccess::Public,
        file_answer: None,
        changes_outgoing_hosts: None,
        starts_job: None,
        stops_job: None,
        clears_jobs: None,
    }
}

fn problem_of(response: &HandlerResponse) -> Option<String> {
    let root = tempfile::tempdir().expect("project");
    let models = ModelTable::read(root.path(), "ts").expect("models");
    RouteResult::problem(&route(), &models, response)
}

fn answer(status: u16, content_type: Option<&str>, text: &str) -> HandlerResponse {
    let headers: HandlerHeaders = content_type
        .map(|value| (String::from("Content-Type"), vec![value.to_owned()]))
        .into_iter()
        .collect();
    let body = HandlerBody {
        encoding: HandlerBodyEncoding::Utf8,
        data: text.to_owned(),
    };
    HandlerResponse::success("reference", status, headers, body)
}

fn error_problem(content_type: Option<&str>, text: &str) -> Option<String> {
    problem_of(&answer(Expected::ERROR_STATUS, content_type, text))
}

#[test]
fn an_error_answer_that_is_not_json_is_not_checked() {
    for content_type in [
        "application/xml",
        "text/plain",
        "text/html; charset=utf-8",
        "application/xml; profile=\"application/json\"",
        "application/octet-stream",
    ] {
        assert_eq!(
            error_problem(Some(content_type), "<Error/>"),
            None,
            "{content_type}"
        );
    }
}

#[test]
fn a_json_error_answer_must_match_a_declared_error() {
    for content_type in [
        None,
        Some("application/json"),
        Some("Application/JSON ; charset=utf-8"),
        Some("application/problem+json"),
        Some("application/vnd.example+json"),
    ] {
        assert_eq!(
            error_problem(content_type, "1").as_deref(),
            Some(Expected::WRONG_SHAPE),
            "{content_type:?}"
        );
        assert_eq!(
            error_problem(content_type, "<Error/>").as_deref(),
            Some(Expected::NOT_JSON),
            "{content_type:?}"
        );
        assert_eq!(
            error_problem(content_type, "\"x\""),
            None,
            "{content_type:?}"
        );
    }
}

#[test]
fn an_empty_error_answer_has_nothing_to_check() {
    for content_type in [None, Some("application/json"), Some("application/xml")] {
        assert_eq!(error_problem(content_type, ""), None, "{content_type:?}");
    }
}

#[test]
fn a_thrown_error_that_no_method_handles_stays_a_mismatch() {
    let failure = HandlerProtocolError::new("KY2203", "Handler failed.");
    let response = HandlerResponse::error("reference", Expected::ERROR_STATUS, failure);
    assert_eq!(problem_of(&response).as_deref(), Some(Expected::NOT_JSON));
}

#[test]
fn a_success_answer_uses_the_same_rule_for_its_type() {
    let empty = answer(200, None, "");
    assert_eq!(
        problem_of(&empty).as_deref(),
        Some("the answer is not valid JSON")
    );
    assert_eq!(
        problem_of(&answer(200, Some("application/xml"), "<Done/>")),
        None
    );
    assert!(problem_of(&answer(200, Some("application/hal+json"), "1")).is_some());
}
