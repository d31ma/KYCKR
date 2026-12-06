use super::after_decision::AfterDecision;
use super::{Dispatch, InvocationLog, MiddlewareOutcome, ProtocolRequest, ServerResponse};
use crate::Failure;
use crate::handler::HandlerSource;
use crate::internal_headers::InternalHeaders;
use axum::body::Body;
use axum::http::{HeaderMap, Response, StatusCode, Uri};
use yckr_contracts::{HandlerRequest, HandlerResponse, HttpMethod};

pub(in crate::server) struct Middleware;

impl Middleware {
    pub(in crate::server) async fn before(
        state: &Dispatch,
        middleware: &HandlerSource,
        uri: &Uri,
        method: HttpMethod,
        headers: &HeaderMap,
    ) -> MiddlewareOutcome {
        let mut protocol_request = Self::request(uri, method);
        protocol_request.operation = String::from("middleware.before");
        ProtocolRequest::copy_headers(&mut protocol_request, headers);
        let result = state.invoke(middleware, &protocol_request).await;
        Self::before_outcome(result, &protocol_request, middleware)
    }

    pub(in crate::server) async fn after(
        state: &Dispatch,
        middleware: &HandlerSource,
        uri: &Uri,
        method: HttpMethod,
        request_headers: &HeaderMap,
        response: Response<Body>,
    ) -> Response<Body> {
        let decision = Self::after_decision(
            state,
            middleware,
            uri,
            method,
            request_headers,
            (response.status(), response.headers()),
        )
        .await;
        decision.apply(response)
    }

    pub(in crate::server) async fn after_decision(
        state: &Dispatch,
        middleware: &HandlerSource,
        uri: &Uri,
        method: HttpMethod,
        request_headers: &HeaderMap,
        answered: (StatusCode, &HeaderMap),
    ) -> AfterDecision {
        let mut protocol_request = Self::request(uri, method);
        protocol_request.operation = String::from("middleware.after");
        ProtocolRequest::copy_headers(&mut protocol_request, request_headers);
        Self::copy_response_headers(&mut protocol_request, answered);
        let result = state.invoke(middleware, &protocol_request).await;
        Self::after_outcome(result, &protocol_request, middleware)
    }

    fn request(uri: &Uri, method: HttpMethod) -> HandlerRequest {
        let mut request = HandlerRequest::route(yckr_core::ttid::generate(), uri.path(), method);
        request.target = ProtocolRequest::target(uri);
        request
    }

    fn before_outcome(
        result: Result<HandlerResponse, Failure>,
        protocol_request: &HandlerRequest,
        middleware: &HandlerSource,
    ) -> MiddlewareOutcome {
        match result {
            Ok(response) if response.status == 204 => MiddlewareOutcome::Continue,
            Ok(response) => MiddlewareOutcome::Respond(ServerResponse::from_middleware(response)),
            Err(failure) => {
                InvocationLog::log_handler_failure(
                    "middleware",
                    protocol_request,
                    middleware,
                    &failure,
                );
                MiddlewareOutcome::Respond(ServerResponse::failure_answer(
                    "Middleware execution",
                    &protocol_request.request_id,
                    &failure,
                ))
            }
        }
    }

    fn after_outcome(
        result: Result<HandlerResponse, Failure>,
        protocol_request: &HandlerRequest,
        middleware: &HandlerSource,
    ) -> AfterDecision {
        match result {
            Ok(decision) => AfterDecision::from_decision(decision),
            Err(failure) => {
                InvocationLog::log_handler_failure(
                    "middleware.after",
                    protocol_request,
                    middleware,
                    &failure,
                );
                AfterDecision::keep()
            }
        }
    }

    fn copy_response_headers(request: &mut HandlerRequest, answered: (StatusCode, &HeaderMap)) {
        let (status, headers) = answered;
        request.headers.insert(
            String::from(InternalHeaders::STATUS),
            vec![status.as_u16().to_string()],
        );
        headers
            .iter()
            .filter_map(|(name, value)| value.to_str().ok().map(|value| (name, value)))
            .for_each(|(name, value)| {
                request
                    .headers
                    .entry(format!("{}{name}", InternalHeaders::RESPONSE_PREFIX))
                    .or_default()
                    .push(value.to_owned());
            });
    }
}
