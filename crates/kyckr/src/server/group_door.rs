use super::ServerResponse;
use super::client_address::ClientAddress;
use super::utils::header_removal::HeaderRemoval;
use crate::{Failure, KyckrCode};
use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::http::header::HOST;
use axum::http::{HeaderMap, Request, Response, StatusCode};
use axum::middleware::Next;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use yckr_core::failure::diagnostic;
use yckr_core::safety::LocalHostName;

#[derive(Clone, Debug)]
pub(in crate::server) struct GroupDoor {
    pub(in crate::server) hosts: Vec<String>,
    pub(in crate::server) address: ClientAddress,
}

impl GroupDoor {
    pub(in crate::server) const CODE: u16 = 2239;
    const INTERNAL_PREFIX: &'static str = "x-yckr-";
    const MESSAGE: &'static str = "This listener does not answer this host name.";
    const HELP: &'static str =
        "Add the host name to listeners.<name>.hosts in server/application.json.";

    pub(in crate::server) async fn check(
        State(door): State<Arc<Self>>,
        ConnectInfo(peer): ConnectInfo<SocketAddr>,
        mut request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        HeaderRemoval::remove_named(request.headers_mut(), Self::is_internal);
        door.address.write(request.headers_mut(), peer.ip());
        let admitted = door.admits(request.headers());
        Self::answer(admitted, request, next).await
    }

    async fn answer(admitted: bool, request: Request<Body>, next: Next) -> Response<Body> {
        if !admitted {
            return Self::refused();
        }
        next.run(request).await
    }

    fn is_internal(name: &str) -> bool {
        name.starts_with(Self::INTERNAL_PREFIX)
    }

    fn admits(&self, headers: &HeaderMap) -> bool {
        let mut values = headers.get_all(HOST).iter();
        let name = values
            .next()
            .filter(|_| values.next().is_none())
            .and_then(|value| value.to_str().ok())
            .map(Self::host_name);
        name.is_some_and(|name| self.admits_name(&name))
    }

    fn admits_name(&self, name: &str) -> bool {
        let listed = self
            .hosts
            .iter()
            .any(|host| host.eq_ignore_ascii_case(name));
        let local = Self::local(name);
        [listed, local].contains(&true)
    }

    fn local(name: &str) -> bool {
        let address = name.trim_start_matches('[').trim_end_matches(']');
        let loopback = address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        [loopback, LocalHostName::is_local(name)].contains(&true)
    }

    fn host_name(value: &str) -> String {
        let trimmed = value.trim().to_ascii_lowercase();
        let without_port = Self::without_port(&trimmed);
        without_port.trim_end_matches('.').to_owned()
    }

    fn without_port(value: &str) -> &str {
        match value.rfind(':') {
            Some(colon) if !value[colon..].contains(']') => &value[..colon],
            _ => value,
        }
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
}

#[cfg(test)]
mod tests {
    use super::GroupDoor;

    #[test]
    fn internal_headers_are_removed() {
        assert!(GroupDoor::is_internal("x-yckr-backend-secret"));
    }

    #[test]
    fn ordinary_headers_are_kept() {
        assert!(!GroupDoor::is_internal("authorization"));
    }

    #[test]
    fn a_host_with_a_port_is_compared_without_the_port() {
        assert_eq!(
            GroupDoor::host_name("Objects.Example.Test:9000"),
            "objects.example.test"
        );
    }

    #[test]
    fn an_ipv6_loopback_host_is_local() {
        assert!(GroupDoor::local(&GroupDoor::host_name("[::1]:9000")));
    }
}
