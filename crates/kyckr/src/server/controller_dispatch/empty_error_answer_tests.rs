use super::EmptyErrorAnswer;
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerProtocolError, HandlerResponse,
};
use yckr_core::plan::{ErrorResponse, Route};
use yckr_core::shape::Shape;

struct Sample;

impl Sample {
    const STATUS: u16 = 404;
    const HANDLER: &'static str = "server/controllers/ObjectsController.go";
    const LINE: &'static str = r#"{"event":"route.error_answer_empty","handler":"server/controllers/ObjectsController.go","method":"getObject","problem":"the error answer has no body, but an error handler declares a JSON body for this status","request_id":"r-1","status":404}"#;

    fn route(verb: &str, return_shape: Shape) -> Route {
        Route {
            verb: verb.to_owned(),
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
                status: Self::STATUS,
                returns: String::new(),
                documentation: String::new(),
                return_shape,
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

    fn answer(status: u16, content_type: Option<&str>, text: &str) -> HandlerResponse {
        let headers: HandlerHeaders = content_type
            .map(|value| (String::from("Content-Type"), vec![value.to_owned()]))
            .into_iter()
            .collect();
        let body = HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: text.to_owned(),
        };
        HandlerResponse::success("r-1", status, headers, body)
    }

    fn line(route: &Route, response: &HandlerResponse) -> Option<String> {
        EmptyErrorAnswer::event(route, Self::HANDLER, response)
    }
}

#[test]
fn an_empty_json_error_answer_writes_one_line() {
    let route = Sample::route("GET", Shape::Model(String::from("Problem")));
    for content_type in [
        None,
        Some("application/json"),
        Some("application/problem+json"),
    ] {
        let answer = Sample::answer(Sample::STATUS, content_type, "");
        assert_eq!(
            Sample::line(&route, &answer).as_deref(),
            Some(Sample::LINE),
            "{content_type:?}"
        );
    }
}

#[test]
fn an_error_answer_that_needs_no_json_body_writes_no_line() {
    let route = Sample::route("GET", Shape::Text);
    for answer in [
        Sample::answer(Sample::STATUS, None, "\"x\""),
        Sample::answer(Sample::STATUS, Some("application/xml"), ""),
        Sample::answer(410, None, ""),
        HandlerResponse::error(
            "r-1",
            Sample::STATUS,
            HandlerProtocolError::new("KY2203", "Handler failed."),
        ),
    ] {
        assert_eq!(Sample::line(&route, &answer), None, "{answer:?}");
    }
}

#[test]
fn a_head_route_and_an_undeclared_body_write_no_line() {
    let empty = Sample::answer(Sample::STATUS, None, "");
    for route in [
        Sample::route("HEAD", Shape::Text),
        Sample::route("GET", Shape::Any),
    ] {
        assert_eq!(Sample::line(&route, &empty), None, "{}", route.verb);
    }
}
