use crate::{Failure, KyckrCode};
use axum::body::{Body, Bytes};
use axum::http::header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, TRANSFER_ENCODING};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Response, StatusCode};
use kyckr_files::answers::{FileAnswer, FileBody, FileReply, FileRequest, FileRoots};
use serde_json::Value;
use std::io::Error;
use std::sync::Arc;
use yckr_core::failure::diagnostic;
use yckr_core::plan::Route;

pub(in crate::server) struct FileRoute;

impl FileRoute {
    const CODE: u16 = 2211;
    const JSON: &'static str = "application/json";
    const ANSWER_BYTES: usize = 64 * 1024;
    const REPLACED: [HeaderName; 4] = [
        CONTENT_LENGTH,
        CONTENT_RANGE,
        TRANSFER_ENCODING,
        CONTENT_TYPE,
    ];

    pub(in crate::server) fn roots(handler_json: Option<&str>) -> Result<Arc<FileRoots>, Failure> {
        let roots = FileRoots::from_document(&Self::document(handler_json))?;
        Ok(Arc::new(roots))
    }

    pub(in crate::server) fn check<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        roots: &FileRoots,
    ) -> Result<(), Failure> {
        routes
            .into_iter()
            .try_for_each(|route| Self::check_route(route, roots))
    }

    pub(in crate::server) async fn answer_if_file(
        roots: &Arc<FileRoots>,
        mapping: &Route,
        asked: (&Method, &HeaderMap),
        handler_answer: Response<Body>,
    ) -> Response<Body> {
        Self::answer_or_pass(roots, mapping, asked, handler_answer).await
    }

    async fn answer_or_pass(
        roots: &Arc<FileRoots>,
        mapping: &Route,
        asked: (&Method, &HeaderMap),
        handler_answer: Response<Body>,
    ) -> Response<Body> {
        if Self::passes(mapping, &handler_answer) {
            return handler_answer;
        }
        Self::answer(roots, mapping, asked, handler_answer).await
    }

    async fn answer(
        roots: &Arc<FileRoots>,
        mapping: &Route,
        (method, request_headers): (&Method, &HeaderMap),
        handler_answer: Response<Body>,
    ) -> Response<Body> {
        let (parts, body) = handler_answer.into_parts();
        let body = axum::body::to_bytes(body, Self::ANSWER_BYTES)
            .await
            .unwrap_or_default();
        let mut request =
            FileRequest::from_headers(method == Method::HEAD, &Self::pairs(request_headers));
        request.handler_type = Self::handler_type(&parts.headers);
        let name = mapping.file_answer.clone().unwrap_or_default();
        let path = Self::path_text(&parts.headers, &body);
        let prepared = Self::prepare(Arc::clone(roots), name, path, request).await;
        Self::finish(prepared, &parts)
    }

    fn passes(mapping: &Route, handler_answer: &Response<Body>) -> bool {
        let not_file = mapping.file_answer.is_none();
        let failed = !handler_answer.status().is_success();
        [not_file, failed].contains(&true)
    }

    fn check_route(route: &Route, roots: &FileRoots) -> Result<(), Failure> {
        match route.file_answer.as_deref() {
            Some(name) if roots.get(name).is_none() => Err(Self::unknown_root(route, name)),
            _ => Ok(()),
        }
    }

    fn unknown_root(route: &Route, name: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The route method '{}' answers with a file from the folder '{name}', which handlers.files does not name.",
                route.method
            ),
            Some(format!(
                "Add handlers.files.{name}.folder to server/application.json."
            )),
            None,
        ))
    }

    fn document(handler_json: Option<&str>) -> Value {
        handler_json
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    }

    fn pairs(headers: &HeaderMap) -> Vec<(String, String)> {
        headers
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
            .collect()
    }

    fn path_text(headers: &HeaderMap, body: &Bytes) -> String {
        if Self::is_json(headers) {
            return serde_json::from_slice::<Option<String>>(body)
                .ok()
                .flatten()
                .unwrap_or_default();
        }
        String::from_utf8_lossy(body).into_owned()
    }

    fn handler_type(headers: &HeaderMap) -> Option<String> {
        headers
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    }

    fn is_json(headers: &HeaderMap) -> bool {
        headers
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with(Self::JSON))
    }

    async fn prepare(
        roots: Arc<FileRoots>,
        name: String,
        path: String,
        request: FileRequest,
    ) -> Option<FileReply> {
        tokio::task::spawn_blocking(move || Self::prepare_now(&roots, &name, &path, &request))
            .await
            .ok()
            .flatten()
    }

    fn prepare_now(
        roots: &FileRoots,
        name: &str,
        path: &str,
        request: &FileRequest,
    ) -> Option<FileReply> {
        let root = roots.get(name)?;
        FileAnswer::prepare(root, path, request)
            .map_err(|refusal| eprintln!("file answer refused: {}", refusal.reason))
            .ok()
    }

    fn finish(
        prepared: Option<FileReply>,
        handler: &axum::http::response::Parts,
    ) -> Response<Body> {
        prepared.map_or_else(Self::not_found, |reply| Self::reply(reply, handler))
    }

    fn not_found() -> Response<Body> {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::NOT_FOUND;
        response
    }

    fn reply(reply: FileReply, handler: &axum::http::response::Parts) -> Response<Body> {
        let status = Self::status(reply.status, handler.status);
        let mut response = Response::new(Self::body(reply.body));
        *response.status_mut() = status;
        Self::copy_reply_headers(response.headers_mut(), &reply.headers);
        Self::copy_handler_headers(response.headers_mut(), &handler.headers);
        response
    }

    fn status(file_status: u16, handler_status: StatusCode) -> StatusCode {
        let file_status = StatusCode::from_u16(file_status).unwrap_or(StatusCode::OK);
        if file_status == StatusCode::OK {
            return handler_status;
        }
        file_status
    }

    fn copy_reply_headers(target: &mut HeaderMap, headers: &[(String, String)]) {
        for (name, value) in headers {
            Self::insert(target, name, value);
        }
    }

    fn insert(target: &mut HeaderMap, name: &str, value: &str) {
        let pair = HeaderName::try_from(name)
            .ok()
            .zip(HeaderValue::from_str(value).ok());
        pair.map(|(name, value)| target.insert(name, value));
    }

    fn copy_handler_headers(target: &mut HeaderMap, handler: &HeaderMap) {
        for (name, value) in handler {
            Self::insert_kept(target, name, value);
        }
    }

    fn insert_kept(target: &mut HeaderMap, name: &HeaderName, value: &HeaderValue) {
        let replaced = Self::REPLACED.contains(name);
        (!replaced).then(|| target.insert(name.clone(), value.clone()));
    }

    fn body(file_body: Option<FileBody>) -> Body {
        file_body.map_or_else(Body::empty, Self::stream)
    }

    fn stream(file_body: FileBody) -> Body {
        let pieces = futures_util::stream::unfold(Some(file_body), Self::next_piece);
        Body::from_stream(pieces)
    }

    async fn next_piece(
        file_body: Option<FileBody>,
    ) -> Option<(Result<Bytes, Error>, Option<FileBody>)> {
        let mut file_body = file_body?;
        let read = tokio::task::spawn_blocking(move || (file_body.read_piece(), file_body))
            .await
            .map_err(Error::other)
            .and_then(|(read, file_body)| read.map(|piece| (piece, file_body)));
        Self::piece(read)
    }

    fn piece(
        read: Result<(Option<Vec<u8>>, FileBody), Error>,
    ) -> Option<(Result<Bytes, Error>, Option<FileBody>)> {
        match read {
            Ok((Some(piece), file_body)) => Some((Ok(Bytes::from(piece)), Some(file_body))),
            Ok((None, _)) => None,
            Err(error) => Some((Err(error), None)),
        }
    }
}
