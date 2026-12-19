use super::{EgressRefusalReport, EgressResolver, EgressRules, EgressTunnel};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use yckr_core::safety::DeclaredHosts;

const LISTED_HOST: &str = "api.example.com";

fn written(report: &EgressRefusalReport, host: &str, now: Instant) -> Option<Value> {
    report
        .line(host, 443, EgressRefusalReport::NOT_LISTED, now)
        .map(|line| serde_json::from_str(&line).expect("the line is JSON"))
}

fn written_host(host: &str) -> String {
    let line = written(&EgressRefusalReport::default(), host, Instant::now()).expect("a line");
    line["host"].as_str().expect("host").to_owned()
}

fn fill(report: &EgressRefusalReport, now: Instant) {
    for number in 0..EgressRefusalReport::MOST_HOSTS {
        let line = written(report, &format!("host-{number}.example"), now);
        assert!(line.is_some());
    }
}

fn rules(answer: &str) -> Arc<EgressRules> {
    let answer = answer.parse().expect("address");
    Arc::new(EgressRules::new(
        DeclaredHosts::listed(&[LISTED_HOST], "outgoing.hosts"),
        EgressResolver::fixed(&[answer]),
    ))
}

async fn answer_to(request: &str, rules: &Arc<EgressRules>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let address = listener.local_addr().expect("address");
    let mut client = TcpStream::connect(address).await.expect("client");
    let (guarded, _) = listener.accept().await.expect("accept");
    client.write_all(request.as_bytes()).await.expect("request");
    EgressTunnel::serve(guarded, Arc::clone(rules)).await;
    let mut answer = String::new();
    client.read_to_string(&mut answer).await.expect("answer");
    answer
}

fn is_already_written(rules: &EgressRules, host: &str) -> bool {
    written(rules.refusals(), host, Instant::now()).is_none()
}

#[test]
fn a_refused_host_writes_one_line_with_its_host_port_and_reason() {
    let line = written(
        &EgressRefusalReport::default(),
        "evil.example",
        Instant::now(),
    );

    assert_eq!(
        line,
        Some(json!({
            "event": "handler.egress_refused",
            "host": "evil.example",
            "port": 443,
            "reason": "not_listed",
        }))
    );
}

#[test]
fn a_second_call_to_one_host_in_one_minute_writes_nothing() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    let first = written(&report, "evil.example", start);

    let second = written(&report, "evil.example", start + Duration::from_secs(59));

    assert!(first.is_some());
    assert_eq!(second, None);
}

#[test]
fn a_call_after_one_minute_writes_a_line_again() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    let first = written(&report, "evil.example", start);

    let later = written(&report, "evil.example", start + Duration::from_mins(1));

    assert!(first.is_some());
    assert_eq!(later, first);
}

#[test]
fn a_host_that_is_called_all_the_time_writes_one_line_each_minute() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    let first = written(&report, "evil.example", start);
    let _quiet = written(&report, "evil.example", start + Duration::from_secs(59));

    let later = written(&report, "evil.example", start + Duration::from_secs(61));

    assert!(first.is_some());
    assert!(later.is_some());
}

#[test]
fn another_host_in_the_same_minute_writes_its_own_line() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    let first = written(&report, "evil.example", start);

    let other = written(&report, "other.example", start);

    assert!(first.is_some());
    assert!(other.is_some());
}

#[test]
fn a_long_host_name_is_cut() {
    assert_eq!(
        written_host(&"a".repeat(10_000)),
        format!("{}...", "a".repeat(253))
    );
}

#[test]
fn a_host_name_of_the_longest_valid_length_is_kept_whole() {
    assert_eq!(written_host(&"a".repeat(253)), "a".repeat(253));
}

#[test]
fn a_strange_host_name_is_escaped() {
    assert_eq!(
        written_host("evil\u{1b}[31m\u{202e}\n.example"),
        "evil\\u{1b}[31m\\u{202e}\\n.example"
    );
}

#[test]
fn a_line_never_holds_the_user_name_or_password_of_an_address() {
    assert_eq!(written_host("reader:secret@evil.example"), "evil.example");
}

#[test]
fn a_line_never_holds_the_query_text_of_an_address() {
    assert_eq!(written_host("evil.example?key=secret"), "evil.example");
}

#[test]
fn hosts_above_the_limit_share_one_line() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    fill(&report, start);

    let shared = written(&report, "one-more.example", start).expect("the shared line");
    let next = written(&report, "two-more.example", start);

    assert_eq!(shared["host"], "(other hosts)");
    assert_eq!(next, None);
}

#[test]
fn hosts_are_forgotten_after_one_minute_so_memory_stays_limited() {
    let report = EgressRefusalReport::default();
    let start = Instant::now();
    fill(&report, start);

    let later = start + Duration::from_mins(1);
    let line = written(&report, "one-more.example", later).expect("a line");

    assert_eq!(line["host"], "one-more.example");
}

#[tokio::test]
async fn a_tunnel_to_an_unlisted_host_is_refused_as_before_and_reported() {
    let rules = rules("93.184.216.34");

    let answer = answer_to("CONNECT evil.example:443 HTTP/1.1\r\n\r\n", &rules).await;

    assert_eq!(
        answer,
        "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\nContent-Length: 93\r\n\r\nTachyon refused a request to evil.example: outgoing.hosts does not list this host (ADR 0068)."
    );
    assert!(is_already_written(&rules, "evil.example"));
}

#[tokio::test]
async fn a_plain_request_to_an_unlisted_host_is_reported() {
    let rules = rules("93.184.216.34");

    let answer = answer_to(
        "GET http://evil.example/path HTTP/1.1\r\nHost: evil.example\r\n\r\n",
        &rules,
    )
    .await;

    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(is_already_written(&rules, "evil.example"));
}

#[tokio::test]
async fn a_listed_host_on_the_metadata_address_is_refused_and_reported() {
    let rules = rules("169.254.169.254");

    let answer = answer_to("CONNECT api.example.com:443 HTTP/1.1\r\n\r\n", &rules).await;

    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(is_already_written(&rules, LISTED_HOST));
}

#[tokio::test]
async fn a_request_the_guard_cannot_read_is_not_reported_as_a_refused_host() {
    let rules = rules("93.184.216.34");

    let answer = answer_to("GET /relative HTTP/1.1\r\n\r\n", &rules).await;

    assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
    assert!(!is_already_written(&rules, "evil.example"));
}
