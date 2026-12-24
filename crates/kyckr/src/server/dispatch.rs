use super::backend_call::BackendCall;
use super::backend_guard::BackendGuard;
use super::body_file_route::BodyFileRoute;
use super::controller_dispatch::{
    EmptyErrorAnswer, NoValueAnswer, RouteAnswer, RouteArguments, RouteRequest, RouteResult,
    RouteVerbs,
};
use super::file_route::FileRoute;
use super::header_aliases::HeaderAliases;
use super::header_check::HeaderCheck;
use super::origin_check::OriginCheck;
use super::outgoing_hosts_answer::OutgoingHostsAnswer;
use super::shared_path_mark::SharedPathMark;
use super::socket_dispatch::{SocketHub, SocketSession};
use super::streamed_answer::StreamedAnswer;
use super::{
    BuiltInAnswer, BuiltInCase, BuiltInRequest, CheckAnswer, DispatchRoute, FoundRoute,
    HandlerEventBridge, InvocationLog, Middleware, MiddlewareOutcome, ProducerTasks,
    ProtocolRequest, RouteAdmission, RouteGuard, ServerResponse, TopicHub, TopicStream,
};
use crate::Failure;
use crate::backend_secret::BackendSecret;
use crate::handler::{HandlerCancellation, HandlerSource, HandlerSupervisor};
use crate::http_methods::HttpMethods;
use crate::yon::built_in_error::BuiltInError;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header::VARY;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Uri};
use kyckr_files::answers::FileRoots;
use kyckr_files::bodies::{BodyFile, BodyFiles, LongCalls};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt as _;
use tower_http::services::ServeDir;
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerRequest, HandlerResponse, HttpMethod,
};
use yckr_core::routing::{RestRefusal, RouteMatch, RouteMethod};
use yckr_serve::framework_paths::FrameworkPaths;
use yckr_serve::topic_paths::TopicPaths;
use yckr_source::page_navigation::PageNavigation;

#[derive(Clone)]
pub(in crate::server) struct Dispatch {
    pub(in crate::server) routes: Arc<Vec<DispatchRoute>>,
    pub(in crate::server) supervisor: Arc<HandlerSupervisor>,
    pub(in crate::server) files: ServeDir,
    pub(in crate::server) middleware: Option<Arc<HandlerSource>>,
    pub(in crate::server) identity: Option<Arc<HandlerSource>>,
    pub(in crate::server) topic_hub: TopicHub,
    pub(in crate::server) topics: Arc<yckr_core::topic_table::TopicTable>,
    pub(in crate::server) sockets: SocketHub,
    pub(in crate::server) cancellation: CancellationToken,
    pub(in crate::server) stopping: CancellationToken,
    pub(in crate::server) producers: ProducerTasks,
    pub(in crate::server) file_roots: Arc<FileRoots>,
    pub(in crate::server) body_files: Option<Arc<BodyFiles>>,
    pub(in crate::server) long_calls: Arc<LongCalls>,
    pub(in crate::server) jobs: Option<super::JobRunner>,
}

impl Dispatch {
    const DRAINED_REQUEST_BYTES: usize = 16 * 1024 * 1024;
    const HEAD_VERB: &'static str = "HEAD";
    pub(in crate::server) const SSE_BRIDGE_BYTES: usize = 16 * 1024;
    pub(in crate::server) const STREAM_EVENT_QUEUE: usize = 2;

    pub(in crate::server) fn into_backend_router(self, secret: Arc<BackendSecret>) -> Router {
        let calls = self.clone();
        let jobs = super::jobs_answer::JobsAnswer::router(self.jobs.clone());
        let origins = Arc::new(self.supervisor.application().app_origins().clone());
        self.routed()
            .layer(axum::middleware::from_fn_with_state(
                calls,
                BackendCall::answer,
            ))
            .merge(jobs)
            .layer(axum::middleware::from_fn_with_state(
                origins,
                OriginCheck::check,
            ))
            .layer(axum::middleware::from_fn_with_state(
                secret,
                BackendGuard::check,
            ))
            .layer(axum::middleware::from_fn(HeaderAliases::remove))
            .layer(axum::middleware::from_fn(HeaderCheck::check))
    }

    pub(in crate::server) fn into_group_router(
        self,
        door: Arc<super::group_door::GroupDoor>,
        origins: Arc<yckr_core::safety::AppOrigins>,
    ) -> Router {
        self.routed()
            .layer(axum::middleware::from_fn_with_state(
                origins,
                OriginCheck::check,
            ))
            .layer(axum::middleware::from_fn_with_state(
                door,
                super::group_door::GroupDoor::check,
            ))
            .layer(axum::middleware::from_fn(HeaderAliases::remove))
            .layer(axum::middleware::from_fn(HeaderCheck::check))
    }

    fn routed(self) -> Router {
        Router::new().fallback(axum::routing::any(Self::handle).with_state(self))
    }

    pub(in crate::server) async fn invoke(
        &self,
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> Result<HandlerResponse, Failure> {
        self.invoke_until_stopped(&self.supervisor, source, request, None)
            .await
    }

    async fn handle(State(state): State<Self>, request: Request<Body>) -> Response<Body> {
        let uri = request.uri().clone();
        let method = HttpMethods::protocol(request.method()).unwrap_or(HttpMethod::Get);
        let request_headers = request.headers().clone();
        let response = Box::pin(state.serve(request)).await;
        state
            .after_middleware(response, &uri, method, &request_headers)
            .await
    }

    async fn after_middleware(
        &self,
        response: Response<Body>,
        uri: &Uri,
        method: HttpMethod,
        request_headers: &HeaderMap,
    ) -> Response<Body> {
        match self.middleware.clone() {
            None => response,
            Some(middleware) => {
                Middleware::after(self, &middleware, uri, method, request_headers, response).await
            }
        }
    }

    async fn serve(&self, request: Request<Body>) -> Response<Body> {
        let path = request.uri().path().to_owned();
        self.serve_with_middleware(&path, request).await
    }

    async fn serve_with_middleware(&self, path: &str, request: Request<Body>) -> Response<Body> {
        let method = HttpMethods::protocol(request.method()).unwrap_or(HttpMethod::Get);
        let outcome = self
            .before_middleware(request.uri(), request.headers(), method)
            .await;
        Box::pin(self.serve_unless_responded(outcome, path, request)).await
    }

    pub(in crate::server) async fn before_middleware(
        &self,
        uri: &Uri,
        headers: &HeaderMap,
        method: HttpMethod,
    ) -> MiddlewareOutcome {
        match self.middleware.clone() {
            None => MiddlewareOutcome::Continue,
            Some(middleware) => Middleware::before(self, &middleware, uri, method, headers).await,
        }
    }

    async fn serve_unless_responded(
        &self,
        outcome: MiddlewareOutcome,
        path: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        match outcome {
            MiddlewareOutcome::Respond(response) => response,
            MiddlewareOutcome::Continue => Box::pin(self.serve_path(path, request)).await,
        }
    }

    async fn serve_path(&self, path: &str, request: Request<Body>) -> Response<Body> {
        let topic = path
            .strip_prefix(TopicPaths::ENDPOINT)
            .map(|topic| Box::pin(TopicStream::open(self, topic, &request)));
        let answer = Self::opened(topic)
            .await
            .or_else(|| Self::framework_answer(path));
        Box::pin(self.serve_unless_answered(answer, path, request)).await
    }

    async fn opened(topic: Option<impl Future<Output = Response<Body>>>) -> Option<Response<Body>> {
        match topic {
            Some(opening) => Some(opening.await),
            None => None,
        }
    }

    fn framework_answer(path: &str) -> Option<Response<Body>> {
        let framework = FrameworkPaths::is_endpoint(path);
        framework.then(|| ServerResponse::text(StatusCode::NOT_FOUND, "Not found."))
    }

    async fn serve_unless_answered(
        &self,
        answer: Option<Response<Body>>,
        path: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        match answer {
            Some(response) => response,
            None => Box::pin(self.serve_route_or_file(path, request)).await,
        }
    }

    async fn serve_route_or_file(&self, path: &str, request: Request<Body>) -> Response<Body> {
        let found = self.find_dispatch_route(path);
        self.serve_found(found, request).await
    }

    async fn serve_found(
        &self,
        found: Option<(Vec<&DispatchRoute>, FoundRoute)>,
        request: Request<Body>,
    ) -> Response<Body> {
        match found {
            None => self.clone().serve_unrouted(request).await,
            Some((entries, found)) => self.serve_found_route(&entries, found, request).await,
        }
    }

    async fn serve_found_route(
        &self,
        entries: &[&DispatchRoute],
        found: FoundRoute,
        mut request: Request<Body>,
    ) -> Response<Body> {
        request.extensions_mut().insert(found.refusal);
        self.serve_mapped_route(entries, found.matched, request)
            .await
    }

    fn find_dispatch_route(&self, path: &str) -> Option<(Vec<&DispatchRoute>, FoundRoute)> {
        let patterns = self.routes.iter().map(|route| route.route.as_str());
        let found = FoundRoute::find(patterns, path)?;
        let entries: Vec<&DispatchRoute> = self
            .routes
            .iter()
            .filter(|route| route.route == found.matched.route)
            .collect();
        let mapped = !entries.is_empty();
        mapped.then_some((entries, found))
    }

    async fn serve_mapped_route(
        &self,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let socket = entries
            .iter()
            .find(|entry| entry.mapping.socket.is_some())
            .copied();
        self.serve_socket_or_http(socket, entries, matched, request)
            .await
    }

    async fn serve_socket_or_http(
        &self,
        socket: Option<&DispatchRoute>,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        match socket {
            Some(entry) => self.open_socket(entry, matched, request).await,
            None => self.serve_http_route(entries, matched, request).await,
        }
    }

    async fn open_socket(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let asked = (request.method(), request.uri(), request.headers());
        let refusal = RouteGuard::refusal(self, &entry.mapping.access, asked).await;
        match refusal {
            Some(response) => response,
            None => SocketSession::open(self, entry, matched, request).await,
        }
    }

    async fn serve_http_route(
        &self,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let shared = SharedPathMark::is_shared(false, &request);
        let response = self.serve_api_route(entries, matched, request).await;
        Self::with_shared_path_vary(shared, response)
    }

    async fn serve_api_route(
        &self,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let method = HttpMethods::protocol(request.method());
        self.serve_known_method(method, entries, matched, request)
            .await
    }

    fn with_shared_path_vary(shared: bool, mut response: Response<Body>) -> Response<Body> {
        let vary = HeaderValue::from_static(PageNavigation::SHARED_PATH_VARY);
        response
            .headers_mut()
            .extend(shared.then_some((VARY, vary)));
        response
    }

    async fn serve_known_method(
        &self,
        method: Option<HttpMethod>,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        match method {
            None => ServerResponse::text(StatusCode::METHOD_NOT_ALLOWED, "Unsupported method."),
            Some(method) => self.serve_method(method, entries, matched, request).await,
        }
    }

    async fn serve_method(
        &self,
        method: HttpMethod,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let mappings: Vec<&yckr_core::plan::Route> =
            entries.iter().map(|entry| entry.mapping.as_ref()).collect();
        let wanted = RouteVerbs::wanted_among(method, &mappings);
        let entry = entries
            .iter()
            .find(|entry| entry.mapping.verb == wanted)
            .copied();
        self.serve_matching_verb(entry, method, entries, matched, request)
            .await
    }

    async fn serve_matching_verb(
        &self,
        entry: Option<&DispatchRoute>,
        method: HttpMethod,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        match entry {
            Some(entry) => self.serve_route(entry, matched, request).await,
            None => {
                self.answer_other_verb(method, entries, matched, request)
                    .await
            }
        }
    }

    async fn answer_other_verb(
        &self,
        method: HttpMethod,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let mappings: Vec<&yckr_core::plan::Route> =
            entries.iter().map(|entry| entry.mapping.as_ref()).collect();
        let verbs = RouteVerbs::allowed(&mappings);
        self.answer_by_verb(method, &verbs, entries, &matched.route, request)
            .await
    }

    async fn answer_by_verb(
        &self,
        method: HttpMethod,
        verbs: &[HttpMethod],
        entries: &[&DispatchRoute],
        route: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        if method == HttpMethod::Options {
            return self
                .answer_options(entries, route, request.uri(), request.headers())
                .await;
        }
        RouteAnswer::method_not_allowed(verbs)
    }

    async fn answer_options(
        &self,
        entries: &[&DispatchRoute],
        route: &str,
        uri: &Uri,
        headers: &HeaderMap,
    ) -> Response<Body> {
        let mut callable = Vec::new();
        let mut refusals = Vec::new();
        for entry in entries {
            let asked = (&Method::OPTIONS, uri, headers);
            let refusal = RouteGuard::refusal(self, &entry.mapping.access, asked).await;
            callable.extend(refusal.is_none().then_some(*entry));
            refusals.extend(refusal);
        }
        Self::options_or_refusal(&callable, refusals.into_iter().next(), route)
    }

    fn options_or_refusal(
        callable: &[&DispatchRoute],
        refusal: Option<Response<Body>>,
        route: &str,
    ) -> Response<Body> {
        match (callable.is_empty(), refusal) {
            (true, Some(response)) => response,
            _ => Self::options_for(callable, route),
        }
    }

    fn options_for(entries: &[&DispatchRoute], route: &str) -> Response<Body> {
        let mappings: Vec<&yckr_core::plan::Route> =
            entries.iter().map(|entry| entry.mapping.as_ref()).collect();
        let typed: Vec<_> = entries
            .iter()
            .map(|entry| (entry.mapping.as_ref(), entry.handler.models()))
            .collect();
        let schema = crate::handler::RouteSchema::for_path(route, &typed);
        RouteAnswer::options(&RouteVerbs::allowed(&mappings), &schema)
    }

    async fn serve_route(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let asked = (request.method(), request.uri(), request.headers());
        let admission = RouteGuard::admission(self, &entry.mapping.access, asked).await;
        let built_in = BuiltInRequest::of(&request);
        let response = match admission {
            RouteAdmission::Refused(response) => response,
            RouteAdmission::Admitted(identity) => {
                Box::pin(self.serve_admitted_route(entry, matched, request, identity)).await
            }
        };
        BuiltInAnswer::shape(self, entry, &built_in, response).await
    }

    async fn serve_admitted_route(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        request: Request<Body>,
        identity: Option<Value>,
    ) -> Response<Body> {
        let answer = self
            .serve_allowed_route(entry, matched, request, identity.as_ref())
            .await;
        let runtime = self.supervisor.runtime_hosts();
        let answer =
            OutgoingHostsAnswer::apply(runtime, entry.mapping.as_ref(), identity.as_ref(), answer)
                .await;
        super::job_answer::JobAnswer::apply(
            self.jobs.as_ref(),
            entry.mapping.as_ref(),
            identity.as_ref(),
            answer,
        )
        .await
    }

    async fn serve_allowed_route(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        request: Request<Body>,
        identity: Option<&Value>,
    ) -> Response<Body> {
        let (mut parts, body) = request.into_parts();
        let received = self.read_body(entry, &mut parts, body).await;
        self.serve_read_body(entry, matched, &parts, received, identity)
            .await
    }

    async fn read_body(
        &self,
        entry: &DispatchRoute,
        parts: &mut Parts,
        body: Body,
    ) -> Result<(Bytes, Option<BodyFile>), Response<Body>> {
        if BodyFileRoute::marked(&entry.mapping) {
            return self.read_body_file(parts, body).await;
        }
        self.read_small_body(body).await
    }

    async fn read_small_body(
        &self,
        body: Body,
    ) -> Result<(Bytes, Option<BodyFile>), Response<Body>> {
        let limit = self.supervisor.application().max_request_bytes();
        axum::body::to_bytes(body, Self::DRAINED_REQUEST_BYTES)
            .await
            .ok()
            .filter(|body| body.len() <= limit)
            .map(|body| (body, None))
            .ok_or_else(|| self.body_too_large())
    }

    async fn read_body_file(
        &self,
        parts: &mut Parts,
        body: Body,
    ) -> Result<(Bytes, Option<BodyFile>), Response<Body>> {
        let file = BodyFileRoute::receive(
            self.body_files.as_ref(),
            &parts.headers,
            body,
            &self.stopping,
        )
        .await?;
        parts.extensions.insert(file.path().to_path_buf());
        Ok((Bytes::new(), Some(file)))
    }

    async fn serve_read_body(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        parts: &Parts,
        received: Result<(Bytes, Option<BodyFile>), Response<Body>>,
        identity: Option<&Value>,
    ) -> Response<Body> {
        match received {
            Err(response) => response,
            Ok((body, file)) => {
                let response = self
                    .serve_route_with_body(entry, matched, parts, &body, identity)
                    .await;
                drop(file);
                response
            }
        }
    }

    fn body_too_large(&self) -> Response<Body> {
        let limit = self.supervisor.application().max_request_bytes();
        let response =
            ServerResponse::text(StatusCode::PAYLOAD_TOO_LARGE, "Request body is too large.");
        BuiltInCase::body_too_large(limit).tag(response)
    }

    async fn serve_route_with_body(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        parts: &Parts,
        body: &Bytes,
        identity: Option<&Value>,
    ) -> Response<Body> {
        let jobs = super::job_listing::JobListing::for_route(
            self.jobs.as_ref(),
            entry.mapping.as_ref(),
            identity,
        );
        let route_request = RouteRequest {
            jobs: &jobs,
            parameters: &matched.parameters,
            query: parts.uri.query(),
            headers: &parts.headers,
            body,
            identity,
            body_file: parts.extensions.get::<PathBuf>().map(PathBuf::as_path),
            extension: RouteRequest::extension(&entry.handler),
        };
        let refusal = parts.extensions.get::<Option<RestRefusal>>();
        let checked = FoundRoute::check(refusal.and_then(Option::as_ref));
        let models = entry.handler.models();
        let arguments = checked
            .and_then(|()| RouteArguments::build(entry.mapping.as_ref(), &route_request, models));
        self.serve_arguments(arguments, entry, matched, parts, body)
            .await
    }

    async fn serve_arguments(
        &self,
        arguments: Result<Vec<serde_json::Value>, super::controller_dispatch::Rejection>,
        entry: &DispatchRoute,
        matched: RouteMatch,
        parts: &Parts,
        body: &Bytes,
    ) -> Response<Body> {
        match arguments {
            Err(rejection) => rejection.response(&matched.route),
            Ok(arguments) => {
                self.serve_with_arguments(arguments, entry, matched, parts, body)
                    .await
            }
        }
    }

    async fn serve_with_arguments(
        &self,
        arguments: Vec<serde_json::Value>,
        entry: &DispatchRoute,
        matched: RouteMatch,
        parts: &Parts,
        body: &Bytes,
    ) -> Response<Body> {
        let method = RouteMethod::parse(&entry.mapping.verb).unwrap_or(HttpMethod::Get);
        let protocol_request = Self::route_handler_request(matched, method, &parts.headers, body);
        self.serve_protocol_request(protocol_request, arguments, entry, parts)
            .await
    }

    async fn serve_protocol_request(
        &self,
        protocol_request: Option<HandlerRequest>,
        arguments: Vec<serde_json::Value>,
        entry: &DispatchRoute,
        parts: &Parts,
    ) -> Response<Body> {
        match protocol_request {
            None => Self::body_not_utf8(),
            Some(protocol_request) => {
                self.run_route(protocol_request, arguments, entry, parts)
                    .await
            }
        }
    }

    fn body_not_utf8() -> Response<Body> {
        let message = "Request body must be UTF-8.";
        let response = ServerResponse::text(StatusCode::BAD_REQUEST, message);
        BuiltInCase::request_rejected("body", "", message).tag(response)
    }

    async fn run_route(
        &self,
        mut protocol_request: HandlerRequest,
        arguments: Vec<serde_json::Value>,
        entry: &DispatchRoute,
        parts: &Parts,
    ) -> Response<Body> {
        protocol_request.arguments = Some(arguments);
        protocol_request.target = ProtocolRequest::target(&parts.uri);
        self.stream_or_answer(entry, protocol_request, parts).await
    }

    async fn stream_or_answer(
        &self,
        entry: &DispatchRoute,
        protocol_request: HandlerRequest,
        parts: &Parts,
    ) -> Response<Body> {
        if entry.mapping.streaming {
            return HandlerEventBridge::start(self, entry, protocol_request);
        }
        self.answer_or_file(entry, &protocol_request, parts).await
    }

    async fn answer_or_file(
        &self,
        entry: &DispatchRoute,
        protocol_request: &HandlerRequest,
        parts: &Parts,
    ) -> Response<Body> {
        let answer = self.answer(entry, protocol_request).await;
        FileRoute::answer_if_file(
            &self.file_roots,
            entry.mapping.as_ref(),
            (&parts.method, &parts.headers),
            answer,
        )
        .await
    }

    async fn answer(
        &self,
        entry: &DispatchRoute,
        protocol_request: &HandlerRequest,
    ) -> Response<Body> {
        let response = self.dispatch_mapped_response(entry, protocol_request).await;
        RouteAnswer::with_status(response, entry.mapping.as_ref())
    }

    async fn dispatch_mapped_response(
        &self,
        entry: &DispatchRoute,
        protocol_request: &HandlerRequest,
    ) -> Response<Body> {
        let longest = BodyFileRoute::longest(&self.long_calls, entry.mapping.as_ref());
        let supervisor = self.route_supervisor(entry);
        let result = self
            .invoke_until_stopped(&supervisor, &entry.handler, protocol_request, longest)
            .await;
        self.log_unhandled(result.as_ref().ok(), entry, protocol_request);
        Self::mapped_answer(result, entry, protocol_request)
    }

    fn log_unhandled(
        &self,
        response: Option<&HandlerResponse>,
        entry: &DispatchRoute,
        request: &HandlerRequest,
    ) {
        let error = response
            .filter(|response| Self::is_unhandled(response))
            .and_then(|response| response.error.as_ref());
        let shows_text = self.supervisor.shows_error_text();
        InvocationLog::log_unhandled_error(request, &entry.handler, error, shows_text);
    }

    fn mapped_answer(
        result: Result<HandlerResponse, Failure>,
        entry: &DispatchRoute,
        protocol_request: &HandlerRequest,
    ) -> Response<Body> {
        let request_id = protocol_request.request_id.as_str();
        match result {
            Ok(response) if CheckAnswer::is_rejection(&response) => {
                CheckAnswer::response(&response, request_id)
            }
            Ok(response) => Self::checked_answer(response, entry, request_id),
            Err(failure) => {
                InvocationLog::log_handler_failure(
                    "handler",
                    protocol_request,
                    &entry.handler,
                    &failure,
                );
                let answer =
                    ServerResponse::failure_answer("Handler execution", request_id, &failure);
                let server_error = answer.status() == StatusCode::INTERNAL_SERVER_ERROR;
                Self::unexpected_when(server_error, answer)
            }
        }
    }

    fn checked_answer(
        response: HandlerResponse,
        entry: &DispatchRoute,
        request_id: &str,
    ) -> Response<Body> {
        let mapping = entry.mapping.as_ref();
        let no_value = NoValueAnswer::applies(mapping, entry.handler.relative_path(), &response);
        let response = NoValueAnswer::handler_answer(no_value, mapping, response);
        let unhandled = Self::is_unhandled(&response);
        EmptyErrorAnswer::log(mapping, entry.handler.relative_path(), &response);
        let problem = RouteResult::problem(mapping, entry.handler.models(), &response);
        let unexpected = [unhandled, problem.is_some()].contains(&true);
        let writer = Self::answer_writer(mapping);
        let mismatch = problem.map(|problem| RouteResult::mismatch(mapping, &problem, request_id));
        let answer =
            mismatch.unwrap_or_else(|| NoValueAnswer::sent_answer(no_value, writer(response)));
        Self::unexpected_when(unexpected, answer)
    }

    fn is_unhandled(response: &HandlerResponse) -> bool {
        let server_error = response.status == StatusCode::INTERNAL_SERVER_ERROR.as_u16();
        [response.error.is_some(), server_error] == [true, true]
    }

    fn unexpected_when(unexpected: bool, response: Response<Body>) -> Response<Body> {
        let case = unexpected.then(|| BuiltInCase::plain(BuiltInError::UNEXPECTED_ERROR));
        BuiltInCase::tag_option(case, response)
    }

    fn answer_writer(mapping: &yckr_core::plan::Route) -> fn(HandlerResponse) -> Response<Body> {
        match (
            mapping.verb == Self::HEAD_VERB,
            mapping.file_answer.is_some(),
        ) {
            (true, _) => StreamedAnswer::from_head_handler,
            (false, true) => StreamedAnswer::from_file_handler,
            (false, false) => StreamedAnswer::from_handler,
        }
    }

    fn route_handler_request(
        matched: RouteMatch,
        method: HttpMethod,
        headers: &HeaderMap,
        body: &[u8],
    ) -> Option<HandlerRequest> {
        let mut request = HandlerRequest::route(yckr_core::ttid::generate(), matched.route, method);
        request.parameters = matched.parameters;
        ProtocolRequest::copy_headers(&mut request, headers);
        if body.is_empty() {
            return Some(request);
        }
        let text = std::str::from_utf8(body).ok()?;
        request.body = Some(HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: text.to_owned(),
        });
        Some(request)
    }

    async fn invoke_until_stopped(
        &self,
        supervisor: &HandlerSupervisor,
        source: &HandlerSource,
        request: &HandlerRequest,
        longest: Option<Duration>,
    ) -> Result<HandlerResponse, Failure> {
        let cancellation = HandlerCancellation::default();
        let invocation = supervisor.invoke_for(source, request, longest, &cancellation);
        tokio::pin!(invocation);
        tokio::select! {
            result = &mut invocation => result,
            () = self.stopping.cancelled() => {
                cancellation.cancel();
                invocation.await
            }
        }
    }

    fn route_supervisor(&self, entry: &DispatchRoute) -> Arc<HandlerSupervisor> {
        entry.mapping.changes_outgoing_hosts.as_deref().map_or_else(
            || Arc::clone(&self.supervisor),
            |group| Arc::new(self.supervisor.trying_outgoing_hosts(group)),
        )
    }

    async fn serve_unrouted(self, request: Request<Body>) -> Response<Body> {
        let Ok(response) = self.files.oneshot(request).await;
        response.map(Body::new)
    }
}
