use super::controller_dispatch::{RouteArguments, RouteRequest};
use super::{
    AccessVerdict, Dispatch, IdentityAnswer, InvocationLog, ProtocolRequest, RouteAdmission,
};
use crate::Failure;
use crate::handler::HandlerSource;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Response, Uri};
use std::collections::BTreeMap;
use yckr_contracts::{HandlerRequest, HandlerResponse, HttpMethod};
use yckr_core::plan::Route;
use yckr_core::route_access::RouteAccess;

pub(crate) struct RouteGuard;

impl RouteGuard {
    const LOG_KIND: &'static str = "identity";

    pub(in crate::server) async fn refusal(
        state: &Dispatch,
        access: &RouteAccess,
        asked: (&Method, &Uri, &HeaderMap),
    ) -> Option<Response<Body>> {
        let answer = Self::answer_when_needed(state, access, asked).await;
        AccessVerdict::of(access, &answer).response()
    }

    pub(in crate::server) async fn admission(
        state: &Dispatch,
        access: &RouteAccess,
        asked: (&Method, &Uri, &HeaderMap),
    ) -> RouteAdmission {
        let answer = Self::answer_when_needed(state, access, asked).await;
        let refusal = AccessVerdict::of(access, &answer).response();
        RouteAdmission::new(refusal, answer.into_identity())
    }

    #[cfg(test)]
    pub(crate) fn allows_anonymous(access: &RouteAccess) -> bool {
        let answer = Self::anonymous_answer(access);
        AccessVerdict::of(access, &answer) == AccessVerdict::Allowed
    }

    #[cfg(test)]
    fn anonymous_answer(access: &RouteAccess) -> IdentityAnswer {
        if access.needs_identity() {
            return IdentityAnswer::Nobody;
        }
        IdentityAnswer::NotAsked
    }

    async fn answer_when_needed(
        state: &Dispatch,
        access: &RouteAccess,
        asked: (&Method, &Uri, &HeaderMap),
    ) -> IdentityAnswer {
        if !access.needs_identity() {
            return IdentityAnswer::NotAsked;
        }
        Self::ask(state, asked).await
    }

    async fn ask(state: &Dispatch, asked: (&Method, &Uri, &HeaderMap)) -> IdentityAnswer {
        let source = state.identity.clone();
        let request = source
            .as_deref()
            .map_or(Err(IdentityAnswer::Failed), |source| {
                Self::request(source, asked)
            });
        Self::invoke_prepared(state, source.as_deref(), request).await
    }

    async fn invoke_prepared(
        state: &Dispatch,
        source: Option<&HandlerSource>,
        request: Result<HandlerRequest, IdentityAnswer>,
    ) -> IdentityAnswer {
        match (source, request) {
            (Some(source), Ok(request)) => Self::invoke(state, source, &request).await,
            (_, Err(answer)) => answer,
            (None, Ok(_)) => IdentityAnswer::Failed,
        }
    }

    async fn invoke(
        state: &Dispatch,
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> IdentityAnswer {
        let result = state.invoke(source, request).await;
        Self::log(&result, request, source);
        IdentityAnswer::read(result)
    }

    fn request(
        source: &HandlerSource,
        (method, uri, headers): (&Method, &Uri, &HeaderMap),
    ) -> Result<HandlerRequest, IdentityAnswer> {
        let route = source.routes().first().ok_or(IdentityAnswer::Failed)?;
        let headers = &ProtocolRequest::with_method(headers, method);
        let arguments = Self::arguments(source, route, uri, headers)?;
        let pattern = route.pattern.clone().unwrap_or_default();
        let mut request =
            HandlerRequest::route(yckr_core::ttid::generate(), pattern, HttpMethod::Get);
        ProtocolRequest::copy_headers(&mut request, headers);
        request.target = ProtocolRequest::target(uri);
        request.arguments = Some(arguments);
        Ok(request)
    }

    fn arguments(
        source: &HandlerSource,
        route: &Route,
        uri: &Uri,
        headers: &HeaderMap,
    ) -> Result<Vec<serde_json::Value>, IdentityAnswer> {
        let parameters = BTreeMap::new();
        let request = RouteRequest {
            jobs: &std::collections::BTreeMap::new(),
            parameters: &parameters,
            query: uri.query(),
            headers,
            body: &[],
            identity: None,
            body_file: None,
            extension: RouteRequest::extension(source),
        };
        RouteArguments::build(route, &request, source.models()).map_err(|_| IdentityAnswer::Nobody)
    }

    fn log(
        result: &Result<HandlerResponse, Failure>,
        request: &HandlerRequest,
        source: &HandlerSource,
    ) {
        if let Err(failure) = result {
            InvocationLog::log_handler_failure(Self::LOG_KIND, request, source, failure);
        }
    }
}

#[cfg(test)]
mod anonymous_rule_tests {
    use super::RouteGuard;
    use yckr_core::route_access::RouteAccess;

    #[test]
    fn only_a_public_route_lets_a_caller_in_without_signing_in() {
        for access in [
            RouteAccess::Missing,
            RouteAccess::Public,
            RouteAccess::SignedIn,
            RouteAccess::Allow(vec![String::from("Admin")]),
            RouteAccess::Allow(Vec::new()),
        ] {
            assert_eq!(
                RouteGuard::allows_anonymous(&access),
                access == RouteAccess::Public,
                "{access:?}"
            );
        }
    }
}
