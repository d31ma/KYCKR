use super::RouteAnswer;
use crate::route_types::ModelTable;
use axum::body::Body;
use axum::http::{Response, StatusCode};
use serde_json::Value;
use yckr_contracts::HandlerResponse;
use yckr_core::plan::{ErrorResponse, Route};
use yckr_core::shape::Shape;
use yckr_core::sorted_json::SortedJson;

pub(in crate::server) struct RouteResult;

impl RouteResult {
    const CONTENT_TYPE: &'static str = "content-type";
    const JSON_ENDINGS: [&'static str; 2] = ["/json", "+json"];
    const PARAMETER_MARK: char = ';';
    const METHOD_ANSWER: u16 = 200;

    pub(in crate::server) fn problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        let success = (200..300).contains(&response.status);
        Self::problem_by_status(success, route, models, response)
    }

    pub(in crate::server) fn mismatch(
        route: &Route,
        problem: &str,
        request_id: &str,
    ) -> Response<Body> {
        let event = serde_json::json!({
            "event": "route.answer_mismatch",
            "request_id": request_id,
            "method": route.method,
            "problem": problem,
        });
        eprintln!("{}", SortedJson::text(&event));
        let body = serde_json::json!({
            "error": "The answer does not match the declared return type.",
            "reference": request_id,
        });
        RouteAnswer::json(StatusCode::INTERNAL_SERVER_ERROR, &body, None)
    }

    fn problem_by_status(
        success: bool,
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        if success {
            return Self::success_problem(route, models, response);
        }
        Self::error_problem(route, models, response)
    }

    fn success_problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        Self::start_problem(route, response)
            .or_else(|| Self::shape_problem(route, models, response))
    }

    fn start_problem(route: &Route, response: &HandlerResponse) -> Option<String> {
        let by_route_method = response.status == Self::METHOD_ANSWER;
        ([route.starts_job.is_some(), by_route_method] == [true, false]).then(|| {
            format!(
                "an error method answered with the success status {}, so no job starts; answer with a status from 400 to 599",
                response.status
            )
        })
    }

    fn shape_problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        Self::checks_answer(route, response)
            .then(|| Self::answer_problem(route, models, response))
            .flatten()
    }

    fn checks_answer(route: &Route, response: &HandlerResponse) -> bool {
        *route.return_shape.inner() != Shape::Any && Self::is_json(response)
    }

    fn answer_problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        serde_json::from_str::<Value>(Self::body_text(response)).map_or_else(
            |_| Some(String::from("the answer is not valid JSON")),
            |value| models.check(&route.return_shape, &value, "answer").err(),
        )
    }

    fn error_problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        Self::checks_error(response)
            .then(|| Self::declared_error_problem(route, models, response))
            .flatten()
    }

    fn declared_error_problem(
        route: &Route,
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        let errors: Vec<&ErrorResponse> = route
            .error_responses
            .iter()
            .filter(|error| error.status == response.status)
            .collect();
        let declared = !errors.is_empty();
        declared
            .then(|| Self::error_answer_problem(&errors, models, response))
            .flatten()
    }

    fn checks_error(response: &HandlerResponse) -> bool {
        let failed = response.error.is_some();
        let written = !Self::body_text(response).is_empty();
        Self::is_json(response) && [failed, written].contains(&true)
    }

    fn error_answer_problem(
        errors: &[&ErrorResponse],
        models: &ModelTable,
        response: &HandlerResponse,
    ) -> Option<String> {
        serde_json::from_str::<Value>(Self::body_text(response)).map_or_else(
            |_| Some(String::from("the error answer is not valid JSON")),
            |value| Self::unmatched_error(errors, models, &value),
        )
    }

    fn unmatched_error(
        errors: &[&ErrorResponse],
        models: &ModelTable,
        value: &Value,
    ) -> Option<String> {
        if errors
            .iter()
            .any(|error| models.check(&error.return_shape, value, "answer").is_ok())
        {
            return None;
        }
        Some(String::from(
            "the error answer does not match a declared error return type",
        ))
    }

    pub(super) fn body_text(response: &HandlerResponse) -> &str {
        response.body.as_ref().map_or("", |body| body.data.as_str())
    }

    pub(super) fn is_json(response: &HandlerResponse) -> bool {
        response
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(Self::CONTENT_TYPE))
            .is_none_or(|(_, values)| values.iter().any(|value| Self::is_json_type(value)))
    }

    fn is_json_type(value: &str) -> bool {
        let media_type = value
            .split(Self::PARAMETER_MARK)
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        Self::JSON_ENDINGS
            .iter()
            .any(|ending| media_type.ends_with(ending))
    }
}
