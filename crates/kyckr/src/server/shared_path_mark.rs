use crate::internal_headers::InternalHeaders;
use axum::body::Body;
use axum::http::Request;

#[derive(Clone, Copy, Debug)]
pub(in crate::server) struct SharedPathMark;

impl SharedPathMark {
    pub(in crate::server) fn keep(request: &mut Request<Body>) {
        let sent = request.headers().contains_key(InternalHeaders::SHARED_PATH);
        Self::mark_when(sent, request);
    }

    pub(in crate::server) fn is_shared(serves_pages: bool, request: &Request<Body>) -> bool {
        let marked = request.extensions().get::<Self>().is_some();
        [serves_pages, marked].contains(&true)
    }

    fn mark_when(sent: bool, request: &mut Request<Body>) {
        if sent {
            request.extensions_mut().insert(Self);
        }
    }
}
