use super::controller_dispatch::{
    RouteAnswer, RouteArguments, RouteRequest, RouteResult, RouteVerbs,
};
use super::socket_dispatch::{SocketHub, SocketSession};
use super::{
    AssetCachePolicy, BuiltInAnswer, BuiltInCase, BuiltInRequest, CheckAnswer, CrossOrigin,
    DispatchRoute, ForwardedHeaders, HandlerEventBridge, HostGuard, HotUpdateHub, InvocationLog,
    Middleware, MiddlewareOutcome, ProducerTasks, ProtocolRequest, RouteAdmission, RouteGuard,
    ServerResponse, StaticFiles, TopicHub, TopicStream,
};
use crate::Failure;
use crate::handler::{HandlerCancellation, HandlerSource, HandlerSupervisor};
use crate::yon::built_in_error::BuiltInError;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header::{ACCEPT, CONTENT_LENGTH, VARY};
use axum::http::request::Parts;
use axum::http::response::Parts as ResponseParts;
use axum::http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Uri};
use serde_json::Value;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tower_http::services::ServeDir;
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerRequest, HandlerResponse, HttpMethod,
};
use yckr_core::routing::{RouteMatch, RouteMethod, match_route};

#[derive(Clone)]
pub(in crate::server) struct Dispatch {
    pub(in crate::server) routes: Arc<Vec<DispatchRoute>>,
    pub(in crate::server) page_routes: Arc<Vec<String>>,
    pub(in crate::server) supervisor: Arc<HandlerSupervisor>,
    pub(in crate::server) files: ServeDir,
    pub(in crate::server) asset_cache: AssetCachePolicy,
    pub(in crate::server) hot_updates: HotUpdateHub,
    pub(in crate::server) watch: bool,
    pub(in crate::server) middleware: Option<Arc<HandlerSource>>,
    pub(in crate::server) identity: Option<Arc<HandlerSource>>,
    pub(in crate::server) topic_hub: TopicHub,
    pub(in crate::server) topics: Arc<yckr_core::topic_table::TopicTable>,
    pub(in crate::server) sockets: SocketHub,
    pub(in crate::server) cancellation: CancellationToken,
    pub(in crate::server) stopping: CancellationToken,
    pub(in crate::server) producers: ProducerTasks,
}

impl Dispatch {
    const DRAINED_REQUEST_BYTES: usize = 16 * 1024 * 1024;
    const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
    pub(in crate::server) const SSE_BRIDGE_BYTES: usize = 16 * 1024;
    pub(in crate::server) const STREAM_EVENT_QUEUE: usize = 2;
    const PAGE_METHODS: [HttpMethod; 2] = [HttpMethod::Get, HttpMethod::Head];
    const FETCH_MODE: &'static str = "sec-fetch-mode";
    const NAVIGATE: &'static str = "navigate";
    const HTML: &'static str = "text/html";
    const SHARED_PATH_VARY: &'static str = "Sec-Fetch-Mode, Accept";

    pub(in crate::server) fn into_router(
        self,
        hosts: &yckr_core::safety::DeclaredHosts,
        guard: HostGuard,
        edge: ForwardedHeaders,
        cross: CrossOrigin,
    ) -> Router {
        let routes = Router::new().fallback(axum::routing::any(Self::handle).with_state(self));
        let routes = guard.protect(cross.protect(routes));
        ServerResponse::defensive_headers(edge.protect(routes), hosts)
    }

    pub(in crate::server) async fn invoke(
        &self,
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> Result<HandlerResponse, Failure> {
        self.invoke_until_stopped(source, request).await
    }

    async fn handle(State(state): State<Self>, request: Request<Body>) -> Response<Body> {
        let uri = request.uri().clone();
        let method = Self::protocol_method(request.method()).unwrap_or(HttpMethod::Get);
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

    const fn protocol_method(method: &Method) -> Option<HttpMethod> {
        match *method {
            Method::DELETE => Some(HttpMethod::Delete),
            Method::GET => Some(HttpMethod::Get),
            Method::HEAD => Some(HttpMethod::Head),
            Method::OPTIONS => Some(HttpMethod::Options),
            Method::PATCH => Some(HttpMethod::Patch),
            Method::POST => Some(HttpMethod::Post),
            Method::PUT => Some(HttpMethod::Put),
            _ => None,
        }
    }

    async fn serve(&self, request: Request<Body>) -> Response<Body> {
        let path = request.uri().path().to_owned();
        let watched = self.watch_response(&path, &request);
        self.serve_unless_watched(watched, &path, request).await
    }

    fn watch_response(&self, path: &str, request: &Request<Body>) -> Option<Response<Body>> {
        if path == HotUpdateHub::LIVE_ENDPOINT && self.watch {
            Some(ServerResponse::text(
                StatusCode::OK,
                &self.hot_updates.sequence().to_string(),
            ))
        } else if path == HotUpdateHub::HOT_ENDPOINT && self.watch {
            Some(
                self.hot_updates
                    .stream(request, &self.producers, &self.cancellation),
            )
        } else if path == HotUpdateHub::DIAGNOSTICS_ENDPOINT && self.watch {
            Some(self.hot_updates.diagnostics_response())
        } else {
            None
        }
    }

    async fn serve_unless_watched(
        &self,
        watched: Option<Response<Body>>,
        path: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        match watched {
            Some(response) => response,
            None => self.serve_with_middleware(path, request).await,
        }
    }

    async fn serve_with_middleware(&self, path: &str, request: Request<Body>) -> Response<Body> {
        let method = Self::protocol_method(request.method()).unwrap_or(HttpMethod::Get);
        let outcome = self
            .before_middleware(request.uri(), request.headers(), method)
            .await;
        Box::pin(self.serve_unless_responded(outcome, path, request)).await
    }

    async fn before_middleware(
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
            .strip_prefix(TopicHub::ENDPOINT)
            .map(|topic| Box::pin(TopicStream::open(self, topic, &request)));
        let answer = Self::opened(topic)
            .await
            .or_else(|| self.framework_answer(path));
        self.serve_unless_answered(answer, path, request).await
    }

    async fn opened(topic: Option<impl Future<Output = Response<Body>>>) -> Option<Response<Body>> {
        match topic {
            Some(opening) => Some(opening.await),
            None => None,
        }
    }

    fn framework_answer(&self, path: &str) -> Option<Response<Body>> {
        if path == HotUpdateHub::LIVE_SCRIPT_ENDPOINT && self.watch {
            Some(ServerResponse::live_script())
        } else if HotUpdateHub::is_endpoint(path) {
            Some(ServerResponse::text(StatusCode::NOT_FOUND, "Not found."))
        } else {
            None
        }
    }

    async fn serve_unless_answered(
        &self,
        answer: Option<Response<Body>>,
        path: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        match answer {
            Some(response) => response,
            None => self.serve_route_or_file(path, request).await,
        }
    }

    async fn serve_route_or_file(&self, path: &str, request: Request<Body>) -> Response<Body> {
        let found = self.find_dispatch_route(path);
        self.serve_found(found, request).await
    }

    async fn serve_found(
        &self,
        found: Option<(Vec<&DispatchRoute>, RouteMatch)>,
        request: Request<Body>,
    ) -> Response<Body> {
        match found {
            None => self.clone().serve_public_static(request).await,
            Some((entries, matched)) => self.serve_mapped_route(&entries, matched, request).await,
        }
    }

    fn find_dispatch_route(&self, path: &str) -> Option<(Vec<&DispatchRoute>, RouteMatch)> {
        let patterns = self.routes.iter().map(|route| route.route.as_str());
        let matched = match_route(patterns, path)?;
        let entries: Vec<&DispatchRoute> = self
            .routes
            .iter()
            .filter(|route| route.route == matched.route)
            .collect();
        let found = !entries.is_empty();
        found.then_some((entries, matched))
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
        let refusal = RouteGuard::refusal(
            self,
            &entry.mapping.access,
            request.uri(),
            request.headers(),
        )
        .await;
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
        let shared = self.page_routes.contains(&matched.route);
        let navigation = [shared, Self::is_page_navigation(&request)] == [true, true];
        let response = if navigation {
            self.clone().serve_static(request).await
        } else {
            self.serve_api_route(entries, matched, request).await
        };
        Self::with_shared_path_vary(shared, response)
    }

    async fn serve_api_route(
        &self,
        entries: &[&DispatchRoute],
        matched: RouteMatch,
        request: Request<Body>,
    ) -> Response<Body> {
        let method = Self::protocol_method(request.method());
        self.serve_known_method(method, entries, matched, request)
            .await
    }

    fn is_page_navigation(request: &Request<Body>) -> bool {
        let reads = Self::protocol_method(request.method())
            .is_some_and(|method| Self::PAGE_METHODS.contains(&method));
        let headers = request.headers();
        let accepts_html = headers
            .get(ACCEPT)
            .and_then(|accept| accept.to_str().ok())
            .is_some_and(|accept| accept.contains(Self::HTML));
        let asks_for_document = headers
            .get(Self::FETCH_MODE)
            .map_or(accepts_html, |mode| mode == Self::NAVIGATE);
        [reads, asks_for_document] == [true, true]
    }

    fn with_shared_path_vary(shared: bool, mut response: Response<Body>) -> Response<Body> {
        let vary = HeaderValue::from_static(Self::SHARED_PATH_VARY);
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
        let wanted = RouteVerbs::wanted(method);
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
        let serves_page = self.page_routes.contains(&matched.route);
        self.answer_by_verb(
            method,
            serves_page,
            &verbs,
            entries,
            &matched.route,
            request,
        )
        .await
    }

    async fn answer_by_verb(
        &self,
        method: HttpMethod,
        serves_page: bool,
        verbs: &[HttpMethod],
        entries: &[&DispatchRoute],
        route: &str,
        request: Request<Body>,
    ) -> Response<Body> {
        if method == HttpMethod::Options {
            self.answer_options(entries, route, request.uri(), request.headers())
                .await
        } else if serves_page && Self::PAGE_METHODS.contains(&method) {
            self.clone().serve_static(request).await
        } else {
            RouteAnswer::method_not_allowed(verbs)
        }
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
            let refusal = RouteGuard::refusal(self, &entry.mapping.access, uri, headers).await;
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
        let admission = RouteGuard::admission(
            self,
            &entry.mapping.access,
            request.uri(),
            request.headers(),
        )
        .await;
        let built_in = BuiltInRequest::of(&request);
        let response = match admission {
            RouteAdmission::Refused(response) => response,
            RouteAdmission::Admitted(identity) => {
                self.serve_allowed_route(entry, matched, request, identity.as_ref())
                    .await
            }
        };
        BuiltInAnswer::shape(self, entry, &built_in, response).await
    }

    async fn serve_allowed_route(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        request: Request<Body>,
        identity: Option<&Value>,
    ) -> Response<Body> {
        let limit = self.supervisor.application().max_request_bytes();
        let (parts, body) = request.into_parts();
        let body = axum::body::to_bytes(body, Self::DRAINED_REQUEST_BYTES)
            .await
            .ok()
            .filter(|body| body.len() <= limit);
        self.serve_route_body(entry, matched, &parts, body, identity)
            .await
    }

    async fn serve_route_body(
        &self,
        entry: &DispatchRoute,
        matched: RouteMatch,
        parts: &Parts,
        body: Option<Bytes>,
        identity: Option<&Value>,
    ) -> Response<Body> {
        match body {
            None => self.body_too_large(),
            Some(body) => {
                self.serve_route_with_body(entry, matched, parts, &body, identity)
                    .await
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
        let route_request = RouteRequest {
            parameters: &matched.parameters,
            query: parts.uri.query(),
            headers: &parts.headers,
            body,
            identity,
        };
        let arguments = RouteArguments::build(
            entry.mapping.as_ref(),
            &route_request,
            entry.handler.models(),
        );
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
        self.stream_or_answer(entry, protocol_request).await
    }

    async fn stream_or_answer(
        &self,
        entry: &DispatchRoute,
        protocol_request: HandlerRequest,
    ) -> Response<Body> {
        if entry.mapping.streaming {
            return HandlerEventBridge::start(self, entry, protocol_request);
        }
        self.answer(entry, &protocol_request).await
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
        let result = self
            .invoke_until_stopped(&entry.handler, protocol_request)
            .await;
        Self::mapped_answer(result, entry, protocol_request)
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
        let unhandled = Self::is_unhandled(&response);
        let problem = RouteResult::problem(mapping, entry.handler.models(), &response);
        let unexpected = [unhandled, problem.is_some()].contains(&true);
        let answer = Self::answer_or_mismatch(problem, response, mapping, request_id);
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

    fn answer_or_mismatch(
        problem: Option<String>,
        response: HandlerResponse,
        mapping: &yckr_core::plan::Route,
        request_id: &str,
    ) -> Response<Body> {
        match problem {
            Some(problem) => RouteResult::mismatch(mapping, &problem, request_id),
            None => ServerResponse::from_handler(response),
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
        source: &HandlerSource,
        request: &HandlerRequest,
    ) -> Result<HandlerResponse, Failure> {
        let cancellation = HandlerCancellation::default();
        let invocation = self.supervisor.invoke(source, request, &cancellation);
        tokio::pin!(invocation);
        tokio::select! {
            result = &mut invocation => result,
            () = self.stopping.cancelled() => {
                cancellation.cancel();
                invocation.await
            }
        }
    }

    async fn serve_public_static(self, request: Request<Body>) -> Response<Body> {
        let public = self.asset_cache.is_public_asset(&request);
        let response = self.serve_static(request).await;
        AssetCachePolicy::mark(public, response)
    }

    async fn serve_static(self, request: Request<Body>) -> Response<Body> {
        let response = StaticFiles::serve(&self.files, &self.page_routes, request).await;
        self.static_answer(response).await
    }

    async fn static_answer(&self, response: Option<Response<Body>>) -> Response<Body> {
        match response {
            None => ServerResponse::text(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Cannot serve generated output.",
            ),
            Some(response) => self.with_live_reload(response).await,
        }
    }

    async fn with_live_reload(&self, response: Response<Body>) -> Response<Body> {
        let html = StaticFiles::is_html_document(&response);
        self.inject_when_watched(html, response).await
    }

    async fn inject_when_watched(&self, html: bool, response: Response<Body>) -> Response<Body> {
        if !self.watch || !html {
            return response;
        }
        self.inject(response).await
    }

    async fn inject(&self, response: Response<Body>) -> Response<Body> {
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, Self::MAX_DOCUMENT_BYTES).await;
        self.injected(parts, bytes)
    }

    fn injected(&self, parts: ResponseParts, bytes: Result<Bytes, axum::Error>) -> Response<Body> {
        match bytes {
            Err(_) => ServerResponse::text(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Generated document is too large to serve.",
            ),
            Ok(bytes) => self.injected_document(parts, bytes),
        }
    }

    fn injected_document(&self, parts: ResponseParts, bytes: Bytes) -> Response<Body> {
        let injected = std::str::from_utf8(&bytes).ok().map(|document| {
            StaticFiles::inject_live_reload(document, self.hot_updates.script_tag())
        });
        Self::document_response(parts, bytes, injected)
    }

    fn document_response(
        mut parts: ResponseParts,
        bytes: Bytes,
        injected: Option<String>,
    ) -> Response<Body> {
        match injected {
            None => Response::from_parts(parts, Body::from(bytes)),
            Some(document) => {
                parts.headers.remove(CONTENT_LENGTH);
                Response::from_parts(parts, Body::from(document))
            }
        }
    }
}
