use super::client_address::ClientAddress;
use super::utils::header_removal::HeaderRemoval;
use axum::body::Body;
use axum::http::{Request, Response};
use axum::middleware::Next;

pub(in crate::server) struct HeaderAliases;

impl HeaderAliases {
    const UNDERSCORE: &'static str = "_";
    const DASH: &'static str = "-";

    pub(in crate::server) async fn remove(
        mut request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        HeaderRemoval::remove_named(request.headers_mut(), Self::is_alias);
        next.run(request).await
    }

    pub(in crate::server) fn is_alias(name: &str) -> bool {
        let dashed = name.replace(Self::UNDERSCORE, Self::DASH);
        let rewritten = dashed != name;
        [rewritten, ClientAddress::is_forwarding(&dashed)] == [true, true]
    }
}
