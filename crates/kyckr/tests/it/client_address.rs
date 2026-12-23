#![allow(clippy::expect_used)]

use crate::support::address_project::AddressProject;

#[tokio::test]
async fn a_second_listener_writes_the_peer_when_no_header_is_sent() {
    let Some(project) = AddressProject::create(AddressProject::NO_PROXY, "127.0.0.1") else {
        return;
    };
    let (script, go) = project.ask_group("").await;
    assert_eq!(script["realIp"], "127.0.0.1", "{script}");
    assert_eq!(script["forwardedFor"], "127.0.0.1", "{script}");
    assert_eq!(script["forwarded"], "for=127.0.0.1;proto=http", "{script}");
    assert_eq!(script["proto"], "http", "{script}");
    assert_eq!(go["realIp"], "127.0.0.1", "{go}");
    assert_eq!(go["remote"], "127.0.0.1:0", "{go}");
}

#[tokio::test]
async fn a_second_listener_replaces_a_false_real_ip_from_a_peer_that_is_no_proxy() {
    let Some(project) = AddressProject::create(AddressProject::NO_PROXY, "127.0.0.1") else {
        return;
    };
    let (script, go) = project.ask_group("X-Real-IP: 6.6.6.6\r\n").await;
    assert_eq!(script["realIp"], "127.0.0.1", "{script}");
    assert_eq!(go["realIp"], "127.0.0.1", "{go}");
    assert_eq!(go["remote"], "127.0.0.1:0", "{go}");
}

#[tokio::test]
async fn a_second_listener_replaces_false_forwarding_headers_from_a_peer_that_is_no_proxy() {
    let Some(project) = AddressProject::create(AddressProject::NO_PROXY, "127.0.0.1") else {
        return;
    };
    let (script, go) = project
        .ask_group(
            "X-Forwarded-For: 6.6.6.6\r\nX-Forwarded-For: 7.7.7.7\r\nForwarded: for=6.6.6.6;proto=https\r\nX-Forwarded-Proto: https\r\n",
        )
        .await;
    assert_eq!(script["realIp"], "127.0.0.1", "{script}");
    assert_eq!(script["forwardedFor"], "127.0.0.1", "{script}");
    assert_eq!(script["forwarded"], "for=127.0.0.1;proto=http", "{script}");
    assert_eq!(script["proto"], "http", "{script}");
    assert_eq!(go["forwardedFor"], "127.0.0.1", "{go}");
    assert_eq!(go["remote"], "127.0.0.1:0", "{go}");
}

#[tokio::test]
async fn a_second_listener_ignores_the_real_ip_that_a_listed_proxy_sends_alone() {
    let Some(project) = AddressProject::create(AddressProject::LOOPBACK_PROXY, "127.0.0.1") else {
        return;
    };
    let (script, go) = project.ask_group("X-Real-IP: 6.6.6.6\r\n").await;
    assert_eq!(script["realIp"], "127.0.0.1", "{script}");
    assert_eq!(go["remote"], "127.0.0.1:0", "{go}");
}

#[tokio::test]
async fn a_second_listener_takes_the_nearest_unlisted_address_of_a_listed_proxy() {
    let Some(project) = AddressProject::create(AddressProject::LOOPBACK_PROXY, "127.0.0.1") else {
        return;
    };
    let (script, go) = project
        .ask_group("X-Forwarded-For: 6.6.6.6, 198.51.100.4, 10.0.0.9\r\nX-Real-IP: 6.6.6.6\r\nX-Forwarded-Proto: https\r\n")
        .await;
    assert_eq!(script["realIp"], "198.51.100.4", "{script}");
    assert_eq!(
        script["forwardedFor"], "6.6.6.6, 198.51.100.4, 10.0.0.9, 127.0.0.1",
        "{script}"
    );
    assert_eq!(script["proto"], "https", "{script}");
    assert_eq!(go["remote"], "198.51.100.4:0", "{go}");
}

#[tokio::test]
async fn a_second_listener_on_ipv6_writes_the_ipv6_peer() {
    let Some(project) = AddressProject::create(AddressProject::NO_PROXY, "::1") else {
        return;
    };
    let (script, go) = project.ask_group("X-Real-IP: 6.6.6.6\r\n").await;
    assert_eq!(script["realIp"], "::1", "{script}");
    assert_eq!(script["forwarded"], "for=\"[::1]\";proto=http", "{script}");
    assert_eq!(go["remote"], "[::1]:0", "{go}");
}

#[tokio::test]
async fn both_listeners_give_a_handler_the_same_client_address() {
    let Some(project) = AddressProject::create(AddressProject::NO_PROXY, "127.0.0.1") else {
        return;
    };
    let (main, group) = project
        .ask_both(
            "X-Forwarded-For: 127.0.0.1\r\nX-Real-IP: 127.0.0.1\r\nForwarded: for=127.0.0.1;proto=http\r\nX-Forwarded-Proto: http\r\n",
            "X-Forwarded-For: 6.6.6.6\r\nX-Real-IP: 6.6.6.6\r\nForwarded: for=6.6.6.6\r\nX-Forwarded-Proto: https\r\n",
        )
        .await;
    assert_eq!(main, group);
}

#[tokio::test]
async fn an_underscore_name_cannot_replace_the_client_address_in_php() {
    let Some(project) = AddressProject::create_php() else {
        return;
    };
    let (main, group) = project
        .ask_php("X-Real-IP: 127.0.0.1\r\nX_Real_IP: 6.6.6.6\r\nX_Forwarded_Host: bank.example\r\n")
        .await;
    assert!(main.contains("address=127.0.0.1;host=none"), "{main}");
    assert!(group.contains("address=127.0.0.1;host=none"), "{group}");
}

#[tokio::test]
async fn a_second_listener_limits_topic_streams_by_the_real_client() {
    let Some(project) = AddressProject::create_topic() else {
        return;
    };
    let answer = project.last_topic_answer().await;
    assert!(answer.starts_with("HTTP/1.1 503"), "{answer}");
    assert!(answer.contains("too many topic streams"), "{answer}");
}
