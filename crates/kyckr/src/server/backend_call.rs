use super::after_decision::AfterDecision;
use super::shared_path_mark::SharedPathMark;
use super::{Dispatch, Middleware, MiddlewareOutcome};
use crate::http_methods::HttpMethods;
use crate::internal_headers::InternalHeaders;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::{HeaderName, HeaderValue};
use axum::http::{HeaderMap, Request, Response, StatusCode, Uri};
use axum::middleware::Next;
use yckr_contracts::HttpMethod;
use yckr_serve::backend_call_names::BackendCallNames;

pub(crate) struct BackendCall;

impl BackendCall {
    pub(in crate::server) async fn answer(
        State(dispatch): State<Dispatch>,
        request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        let call = request
            .headers()
            .get(InternalHeaders::BACKEND_CALL)
            .and_then(|value| value.to_str().ok())
            .map(String::from);
        Self::answer_call(&dispatch, call.as_deref(), request, next).await
    }

    async fn answer_call(
        dispatch: &Dispatch,
        call: Option<&str>,
        request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        match call {
            Some(BackendCallNames::MIDDLEWARE_BEFORE) => {
                Self::before(dispatch, Self::call_of(&request)).await
            }
            Some(BackendCallNames::MIDDLEWARE_AFTER) => {
                Self::after(dispatch, Self::call_of(&request)).await
            }
            _ => next.run(Self::without_internal_headers(request)).await,
        }
    }

    fn call_of(request: &Request<Body>) -> (Uri, HttpMethod, HeaderMap) {
        let method = HttpMethods::protocol(request.method()).unwrap_or(HttpMethod::Get);
        (request.uri().clone(), method, request.headers().clone())
    }

    async fn before(dispatch: &Dispatch, call: (Uri, HttpMethod, HeaderMap)) -> Response<Body> {
        let (uri, method, sent) = call;
        let headers = Self::caller_headers(&sent);
        let outcome = dispatch.before_middleware(&uri, &headers, method).await;
        Self::before_answer(outcome)
    }

    fn before_answer(outcome: MiddlewareOutcome) -> Response<Body> {
        match outcome {
            MiddlewareOutcome::Continue => {
                Self::marked(Response::new(Body::empty()), BackendCallNames::CONTINUE)
            }
            MiddlewareOutcome::Respond(response) => {
                Self::marked(response, BackendCallNames::RESPOND)
            }
        }
    }

    async fn after(dispatch: &Dispatch, call: (Uri, HttpMethod, HeaderMap)) -> Response<Body> {
        let (uri, method, sent) = call;
        let headers = Self::caller_headers(&sent);
        let status = Self::answered_status(&sent);
        let answered = Self::answered_headers(&sent);
        let decision =
            Self::after_decision(dispatch, (&uri, method), &headers, (status, &answered)).await;
        Self::after_answer(decision)
    }

    async fn after_decision(
        dispatch: &Dispatch,
        target: (&Uri, HttpMethod),
        headers: &HeaderMap,
        answered: (StatusCode, &HeaderMap),
    ) -> AfterDecision {
        let Some(middleware) = dispatch.middleware.clone() else {
            return AfterDecision::keep();
        };
        let (uri, method) = target;
        Middleware::after_decision(dispatch, &middleware, uri, method, headers, answered).await
    }

    fn after_answer(decision: AfterDecision) -> Response<Body> {
        match decision {
            AfterDecision::Replace(response) => Self::marked(response, BackendCallNames::REPLACE),
            AfterDecision::AddHeaders(headers) => Self::header_list(&headers),
        }
    }

    fn header_list(headers: &[(HeaderName, HeaderValue)]) -> Response<Body> {
        let pairs: Vec<(&str, &str)> = headers
            .iter()
            .filter_map(|(name, value)| value.to_str().ok().map(|value| (name.as_str(), value)))
            .collect();
        let list = serde_json::to_string(&pairs).unwrap_or_else(|_| String::from("[]"));
        let mut response =
            Self::marked(Response::new(Body::empty()), BackendCallNames::ADD_HEADERS);
        let value = HeaderValue::try_from(list).unwrap_or_else(|_| HeaderValue::from_static("[]"));
        response
            .headers_mut()
            .insert(InternalHeaders::HEADER_LIST, value);
        response
    }

    fn answered_status(headers: &HeaderMap) -> StatusCode {
        headers
            .get(InternalHeaders::STATUS)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u16>().ok())
            .and_then(|value| StatusCode::from_u16(value).ok())
            .unwrap_or(StatusCode::OK)
    }

    fn answered_headers(headers: &HeaderMap) -> HeaderMap {
        let mut answered = HeaderMap::new();
        for (name, value) in headers {
            Self::append_answered(&mut answered, name, value);
        }
        answered
    }

    fn append_answered(answered: &mut HeaderMap, name: &HeaderName, value: &HeaderValue) {
        let Some(original) = name.as_str().strip_prefix(InternalHeaders::RESPONSE_PREFIX) else {
            return;
        };
        let Ok(original) = HeaderName::try_from(original) else {
            return;
        };
        answered.append(original, value.clone());
    }

    fn caller_headers(headers: &HeaderMap) -> HeaderMap {
        let mut headers = headers.clone();
        InternalHeaders::restore_framing(&mut headers);
        InternalHeaders::restore_hops(&mut headers);
        InternalHeaders::remove_from(&mut headers);
        headers
    }

    fn without_internal_headers(mut request: Request<Body>) -> Request<Body> {
        SharedPathMark::keep(&mut request);
        InternalHeaders::restore_hops(request.headers_mut());
        InternalHeaders::remove_from(request.headers_mut());
        request
    }

    fn marked(mut response: Response<Body>, marker: &'static str) -> Response<Body> {
        response.headers_mut().insert(
            InternalHeaders::BACKEND_CALL,
            HeaderValue::from_static(marker),
        );
        response
    }
}
