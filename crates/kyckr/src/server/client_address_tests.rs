use super::client_address::ClientAddress;
use axum::http::{HeaderMap, HeaderValue};
use std::net::IpAddr;
use yckr_core::safety::TrustedProxies;

fn spoofed() -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in [
        ("x-forwarded-for", "6.6.6.6"),
        ("forwarded", "for=6.6.6.6;proto=https"),
        ("x-real-ip", "6.6.6.6"),
        ("x-forwarded-host", "bank.example"),
        ("x-forwarded-proto", "https"),
        ("x-forwarded-port", "443"),
        ("x-forwarded-prefix", "/admin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers
}

fn edge(trusted: &[&str]) -> ClientAddress {
    ClientAddress::new(TrustedProxies::parse(trusted).expect("trusted proxies"))
}

fn address(text: &str) -> IpAddr {
    text.parse().expect("address")
}

fn value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

#[test]
fn a_direct_client_cannot_spoof_its_address_with_forwarding_headers() {
    let mut headers = spoofed();

    edge(&[]).write(&mut headers, address("203.0.113.9"));

    assert_eq!(value(&headers, "x-forwarded-for"), Some("203.0.113.9"));
    assert_eq!(value(&headers, "x-real-ip"), Some("203.0.113.9"));
    assert_eq!(
        value(&headers, "forwarded"),
        Some("for=203.0.113.9;proto=http")
    );
    assert_eq!(value(&headers, "x-forwarded-proto"), Some("http"));
    assert_eq!(value(&headers, "x-forwarded-host"), None);
    assert_eq!(value(&headers, "x-forwarded-port"), None);
    assert_eq!(value(&headers, "x-forwarded-prefix"), None);
}

#[test]
fn loopback_is_not_trusted_unless_it_is_listed() {
    let mut headers = spoofed();

    edge(&[]).write(&mut headers, address("127.0.0.1"));

    assert_eq!(value(&headers, "x-real-ip"), Some("127.0.0.1"));
    assert_eq!(value(&headers, "x-forwarded-for"), Some("127.0.0.1"));
}

#[test]
fn a_trusted_proxy_keeps_the_chain_and_names_the_nearest_untrusted_client() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_static("6.6.6.6, 198.51.100.4"),
    );
    headers.insert("forwarded", HeaderValue::from_static("for=198.51.100.4"));
    headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
    headers.insert("x-real-ip", HeaderValue::from_static("6.6.6.6"));

    edge(&["10.0.0.0/8"]).write(&mut headers, address("10.1.2.3"));

    assert_eq!(
        value(&headers, "x-forwarded-for"),
        Some("6.6.6.6, 198.51.100.4, 10.1.2.3")
    );
    assert_eq!(value(&headers, "x-real-ip"), Some("198.51.100.4"));
    assert_eq!(
        value(&headers, "forwarded"),
        Some("for=198.51.100.4, for=10.1.2.3;proto=http")
    );
    assert_eq!(value(&headers, "x-forwarded-proto"), Some("https"));
}

#[test]
fn a_chain_of_trusted_proxies_is_skipped_to_reach_the_client() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_static("198.51.100.4, 10.0.0.9"),
    );

    edge(&["10.0.0.0/8"]).write(&mut headers, address("10.1.2.3"));

    assert_eq!(value(&headers, "x-real-ip"), Some("198.51.100.4"));
}

#[test]
fn a_malformed_hop_stops_the_walk_at_the_last_trusted_proxy() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_static("198.51.100.4, not-an-address"),
    );

    edge(&["10.0.0.0/8"]).write(&mut headers, address("10.1.2.3"));

    assert_eq!(value(&headers, "x-real-ip"), Some("10.1.2.3"));
}

#[test]
fn an_ipv6_peer_is_quoted_in_the_forwarded_header() {
    let mut headers = HeaderMap::new();

    edge(&[]).write(&mut headers, address("2001:db8::7"));

    assert_eq!(
        value(&headers, "forwarded"),
        Some("for=\"[2001:db8::7]\";proto=http")
    );
    assert_eq!(value(&headers, "x-real-ip"), Some("2001:db8::7"));
}

fn with_raw(name: &'static str, bytes: &[u8]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(name, HeaderValue::from_bytes(bytes).expect("raw value"));
    headers
}

#[test]
fn a_trusted_proxy_keeps_an_earlier_hop_written_as_utf8_text() {
    let mut headers = with_raw("forwarded", "for=\"_caf\u{e9}\"".as_bytes());

    edge(&["10.0.0.1"]).write(&mut headers, address("10.0.0.1"));

    let forwarded = headers.get("forwarded").expect("forwarded").as_bytes();
    assert_eq!(
        forwarded,
        "for=\"_caf\u{e9}\", for=10.0.0.1;proto=http".as_bytes()
    );
}

#[test]
fn an_ipv4_peer_on_an_ipv6_socket_is_written_and_trusted_as_ipv4() {
    let mut headers = HeaderMap::new();
    headers.insert("x-forwarded-for", HeaderValue::from_static("198.51.100.4"));

    edge(&["10.0.0.0/8"]).write(&mut headers, address("::ffff:10.1.2.3"));

    assert_eq!(value(&headers, "x-real-ip"), Some("198.51.100.4"));
    assert_eq!(
        value(&headers, "x-forwarded-for"),
        Some("198.51.100.4, 10.1.2.3")
    );
}

#[test]
fn a_real_ip_from_a_trusted_proxy_without_a_chain_is_replaced() {
    let mut headers = HeaderMap::new();
    headers.insert("x-real-ip", HeaderValue::from_static("6.6.6.6"));

    edge(&["10.0.0.0/8"]).write(&mut headers, address("10.1.2.3"));

    assert_eq!(value(&headers, "x-real-ip"), Some("10.1.2.3"));
}

#[test]
fn every_repeated_chain_line_of_a_trusted_proxy_is_read_in_order() {
    let mut headers = HeaderMap::new();
    headers.append("x-forwarded-for", HeaderValue::from_static("6.6.6.6"));
    headers.append("x-forwarded-for", HeaderValue::from_static("198.51.100.4"));

    edge(&["10.0.0.0/8"]).write(&mut headers, address("10.1.2.3"));

    assert_eq!(value(&headers, "x-real-ip"), Some("198.51.100.4"));
    assert_eq!(headers.get_all("x-forwarded-for").iter().count(), 1);
}

#[test]
fn an_unknown_x_forwarded_name_from_a_direct_client_is_removed() {
    let mut headers = HeaderMap::new();
    headers.insert("x-forwarded-user", HeaderValue::from_static("admin"));

    edge(&[]).write(&mut headers, address("203.0.113.9"));

    assert_eq!(value(&headers, "x-forwarded-user"), None);
}
