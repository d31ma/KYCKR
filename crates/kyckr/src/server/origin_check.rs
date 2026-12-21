use super::ServerResponse;
use crate::{Failure, KyckrCode};
use axum::body::Body;
use axum::extract::State;
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use axum::middleware::Next;
use std::sync::Arc;
use yckr_core::failure::diagnostic;
use yckr_core::safety::AppOrigins;

pub(in crate::server) struct OriginCheck;

impl OriginCheck {
    pub(in crate::server) const CODE: u16 = 2237;
    const FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");
    const FORWARDED_PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");
    const SAME_ORIGIN: &'static str = "same-origin";
    const PLAIN_SCHEME: &'static str = "http";
    const UNSAFE_METHODS: [Method; 4] = [Method::POST, Method::PUT, Method::PATCH, Method::DELETE];
    const MESSAGE: &'static str =
        "This request changes data, and it came from a page on another site.";
    const HELP: &'static str = "Send it from a page on this server, or list the page's origin in server.origins in server/application.json.";

    pub(in crate::server) async fn check(
        State(origins): State<Arc<AppOrigins>>,
        request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        let unsafe_method = Self::UNSAFE_METHODS.contains(request.method());
        let allowed = Self::allows(request.headers(), &origins);
        Self::answer([unsafe_method, allowed] == [true, false], request, next).await
    }

    pub(in crate::server) fn allows(headers: &HeaderMap, origins: &AppOrigins) -> bool {
        let origin = Self::single_origin(headers);
        Self::allows_present(origin.as_deref(), headers, origins)
    }

    async fn answer(refused: bool, request: Request<Body>, next: Next) -> Response<Body> {
        if refused {
            return Self::refused();
        }
        next.run(request).await
    }

    fn refused() -> Response<Body> {
        let failure = Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            String::from(Self::MESSAGE),
            Some(String::from(Self::HELP)),
            None,
        ));
        ServerResponse::text(StatusCode::FORBIDDEN, &failure.to_string())
    }

    fn single_origin(headers: &HeaderMap) -> Option<String> {
        let mut values = headers.get_all(ORIGIN).iter();
        Self::only_value(values.next(), values.next())
    }

    fn only_value(first: Option<&HeaderValue>, second: Option<&HeaderValue>) -> Option<String> {
        match (first, second) {
            (None, _) => None,
            (Some(value), None) => Some(value.to_str().unwrap_or_default().to_owned()),
            (Some(_), Some(_)) => Some(String::new()),
        }
    }

    fn allows_present(origin: Option<&str>, headers: &HeaderMap, origins: &AppOrigins) -> bool {
        origin.is_none_or(|origin| Self::allows_origin(origin, headers, origins))
    }

    fn allows_origin(origin: &str, headers: &HeaderMap, origins: &AppOrigins) -> bool {
        let listed = origins.allows(origin);
        let same = Self::same_origin(origin, headers);
        [listed, same].contains(&true)
    }

    fn same_origin(origin: &str, headers: &HeaderMap) -> bool {
        Self::header_text(headers, &Self::FETCH_SITE).map_or_else(
            || Self::matches_request(origin, headers),
            |site| site.eq_ignore_ascii_case(Self::SAME_ORIGIN),
        )
    }

    fn matches_request(origin: &str, headers: &HeaderMap) -> bool {
        let theirs = Self::parts_of(origin);
        let ours = Self::request_origin(headers);
        theirs
            .zip(ours)
            .is_some_and(|(theirs, ours)| theirs == ours)
    }

    fn request_origin(headers: &HeaderMap) -> Option<(String, String, u16)> {
        let scheme = Self::request_scheme(headers);
        let host = Self::header_text(headers, &HOST)?;
        Self::parts_of(&format!("{scheme}://{host}"))
    }

    fn request_scheme(headers: &HeaderMap) -> String {
        Self::header_text(headers, &Self::FORWARDED_PROTO)
            .and_then(|protocols| protocols.split(',').next())
            .map_or_else(
                || String::from(Self::PLAIN_SCHEME),
                |first| first.trim().to_ascii_lowercase(),
            )
    }

    fn parts_of(text: &str) -> Option<(String, String, u16)> {
        let address = url::Url::parse(text).ok()?;
        let host = address
            .host_str()?
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let port = address.port_or_known_default()?;
        Some((address.scheme().to_owned(), host, port))
    }

    fn header_text<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
        headers.get(name).and_then(|value| value.to_str().ok())
    }
}
