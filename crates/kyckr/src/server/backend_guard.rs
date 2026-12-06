use crate::backend_secret::BackendSecret;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, Request, Response, StatusCode};
use axum::middleware::Next;
use std::sync::Arc;

pub(crate) struct BackendGuard;

impl BackendGuard {
    pub(crate) const REFUSED: &'static str =
        "This server answers only the Tachyon development server that started it.\n";
    const PLAIN_TEXT: &'static str = "text/plain; charset=utf-8";

    pub(crate) async fn check(
        State(secret): State<Arc<BackendSecret>>,
        mut request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        let supplied = request.headers_mut().remove(BackendSecret::HEADER);
        let admitted = secret.matches(supplied.as_ref());
        Self::answer(admitted, request, next).await
    }

    async fn answer(admitted: bool, request: Request<Body>, next: Next) -> Response<Body> {
        if !admitted {
            return Self::refused();
        }
        next.run(request).await
    }

    fn refused() -> Response<Body> {
        let mut response = Response::new(Body::from(Self::REFUSED));
        *response.status_mut() = StatusCode::FORBIDDEN;
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(Self::PLAIN_TEXT));
        response
    }
}
