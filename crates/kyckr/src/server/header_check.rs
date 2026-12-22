use super::ServerResponse;
use crate::{Failure, KyckrCode};
use axum::body::Body;
use axum::http::{HeaderMap, Request, Response, StatusCode};
use axum::middleware::Next;
use yckr_core::failure::diagnostic;

pub(in crate::server) struct HeaderCheck;

impl HeaderCheck {
    pub(in crate::server) const CODE: u16 = 2238;
    const MESSAGE: &'static str = "A request header value is not valid UTF-8 text.";
    const HELP: &'static str = "Send every header value as UTF-8 text.";

    pub(in crate::server) async fn check(request: Request<Body>, next: Next) -> Response<Body> {
        let readable = Self::all_text(request.headers());
        Self::answer(readable, request, next).await
    }

    async fn answer(readable: bool, request: Request<Body>, next: Next) -> Response<Body> {
        if !readable {
            return Self::refused();
        }
        next.run(request).await
    }

    fn all_text(headers: &HeaderMap) -> bool {
        headers
            .values()
            .all(|value| std::str::from_utf8(value.as_bytes()).is_ok())
    }

    fn refused() -> Response<Body> {
        let failure = Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            String::from(Self::MESSAGE),
            Some(String::from(Self::HELP)),
            None,
        ));
        ServerResponse::text(StatusCode::BAD_REQUEST, &failure.to_string())
    }
}
