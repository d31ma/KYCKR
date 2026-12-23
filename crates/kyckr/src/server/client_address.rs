use super::utils::header_removal::HeaderRemoval;
use axum::http::header::FORWARDED;
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use std::net::IpAddr;
use yckr_core::safety::TrustedProxies;
use yckr_serve::header_names::HeaderNames;

#[derive(Clone, Debug)]
pub(in crate::server) struct ClientAddress {
    trusted: TrustedProxies,
}

impl ClientAddress {
    const FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");
    const FORWARDED_PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");
    const FORWARDED_PREFIX: &'static str = "x-forwarded-";
    const LIST_SEPARATOR: char = ',';
    const JOINED_SEPARATOR: &'static str = ", ";
    const SCHEME: &'static str = "http";

    pub(in crate::server) const fn new(trusted: TrustedProxies) -> Self {
        Self { trusted }
    }

    pub(in crate::server) fn write(&self, headers: &mut HeaderMap, peer: IpAddr) {
        let peer = peer.to_canonical();
        self.remove_untrusted(headers, peer);
        let hop = self.hop_headers(headers, peer);
        Self::replace(headers, hop);
    }

    pub(in crate::server) fn is_forwarding(name: &str) -> bool {
        let prefixed = name.starts_with(Self::FORWARDED_PREFIX);
        let named = [FORWARDED, HeaderNames::REAL_IP]
            .iter()
            .any(|header| header.as_str() == name);
        [prefixed, named].contains(&true)
    }

    fn remove_untrusted(&self, headers: &mut HeaderMap, peer: IpAddr) {
        if !self.trusted.contains(peer) {
            HeaderRemoval::remove_named(headers, Self::is_forwarding);
        }
    }

    fn hop_headers(&self, headers: &HeaderMap, peer: IpAddr) -> [(HeaderName, String); 4] {
        let chain = Self::joined(headers, &Self::FORWARDED_FOR, &peer.to_string());
        let client = self.client(&chain, peer);
        let forwarded = Self::joined(headers, &FORWARDED, &Self::forwarded_node(peer));
        let proto = headers
            .get(Self::FORWARDED_PROTO)
            .and_then(Self::text)
            .unwrap_or(Self::SCHEME)
            .to_owned();
        [
            (Self::FORWARDED_FOR, chain),
            (FORWARDED, forwarded),
            (HeaderNames::REAL_IP, client.to_string()),
            (Self::FORWARDED_PROTO, proto),
        ]
    }

    fn replace(headers: &mut HeaderMap, values: [(HeaderName, String); 4]) {
        for (name, value) in values {
            headers.remove(&name);
            let written = HeaderValue::from_bytes(value.as_bytes()).ok();
            headers.extend(written.map(|value| (name, value)));
        }
    }

    fn client(&self, chain: &str, peer: IpAddr) -> IpAddr {
        let hops = Self::readable_hops(chain);
        let farthest = hops.last().copied().unwrap_or(peer);
        hops.into_iter()
            .find(|hop| !self.trusted.contains(*hop))
            .unwrap_or(farthest)
    }

    fn readable_hops(chain: &str) -> Vec<IpAddr> {
        chain
            .rsplit(Self::LIST_SEPARATOR)
            .map_while(|hop| hop.trim().parse::<IpAddr>().ok())
            .map(|hop| hop.to_canonical())
            .collect()
    }

    fn joined(headers: &HeaderMap, name: &HeaderName, added: &str) -> String {
        let earlier = headers
            .get_all(name)
            .iter()
            .filter_map(Self::text)
            .map(str::trim)
            .filter(|value| !value.is_empty());
        earlier
            .chain([added])
            .collect::<Vec<_>>()
            .join(Self::JOINED_SEPARATOR)
    }

    fn text(value: &HeaderValue) -> Option<&str> {
        std::str::from_utf8(value.as_bytes()).ok()
    }

    fn forwarded_node(peer: IpAddr) -> String {
        match peer {
            IpAddr::V4(address) => format!("for={address};proto={}", Self::SCHEME),
            IpAddr::V6(address) => format!("for=\"[{address}]\";proto={}", Self::SCHEME),
        }
    }
}
