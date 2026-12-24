use super::RouteResult;
use crate::handler::StreamedBodies;
use yckr_contracts::HandlerResponse;
use yckr_core::plan::{ErrorResponse, Route};
use yckr_core::shape::Shape;
use yckr_core::sorted_json::SortedJson;

pub(in crate::server) struct EmptyErrorAnswer;

impl EmptyErrorAnswer {
    const EVENT: &'static str = "route.error_answer_empty";
    const HEAD_VERB: &'static str = "HEAD";
    const PROBLEM: &'static str =
        "the error answer has no body, but an error handler declares a JSON body for this status";

    pub(in crate::server) fn log(route: &Route, handler: &str, response: &HandlerResponse) {
        Self::write_event(Self::event(route, handler, response).as_deref());
    }

    pub(super) fn event(
        route: &Route,
        handler: &str,
        response: &HandlerResponse,
    ) -> Option<String> {
        Self::forgets_the_body(route, response).then(|| {
            SortedJson::text(&serde_json::json!({
                "event": Self::EVENT,
                "request_id": response.request_id,
                "method": route.method,
                "handler": handler,
                "status": response.status,
                "problem": Self::PROBLEM,
            }))
        })
    }

    fn write_event(event: Option<&str>) {
        if let Some(event) = event {
            eprintln!("{event}");
        }
    }

    fn forgets_the_body(route: &Route, response: &HandlerResponse) -> bool {
        [
            route.verb != Self::HEAD_VERB,
            response.error.is_none(),
            RouteResult::is_json(response),
            RouteResult::body_text(response).is_empty(),
            Self::declares_a_body(route, response.status),
            !StreamedBodies::waits(&response.request_id),
        ]
        .iter()
        .all(|holds| *holds)
    }

    fn declares_a_body(route: &Route, status: u16) -> bool {
        route
            .error_responses
            .iter()
            .filter(|error| error.status == status)
            .any(Self::names_a_shape)
    }

    fn names_a_shape(error: &ErrorResponse) -> bool {
        *error.return_shape.inner() != Shape::Any
    }
}
