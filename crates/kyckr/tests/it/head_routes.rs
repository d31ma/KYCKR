#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct HeadProject;

impl HeadProject {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const DATE: &'static str = "20261220T000000Z";
    const FIVE_GIB: &'static str = "5368709120";
    const SIGNED_HEAD: &'static str =
        "7d01cae6271de391b7dd3d850b62e39b7053ed07b796c6379fa919ddd541ea6e";
    const SIGNED_GET: &'static str =
        "0bd08638c3b879bf479b9de7d4fef2f26a7bc3c87f29e9b51eba0d01a51da056";
    const SIGNED_PUT: &'static str =
        "c14e1a87acd1becaf26955161f83f0e2d0cec2b00121ec015485934d3b76ce4d";
    const SIGNED_DELETE: &'static str =
        "2034d51700685fd11a370f6620f0325139f772932b279a2ca5125e7b9637c050";
    const FILES: [(&'static str, &'static str); 4] = [
        ("server/roles/Reader.js", "export default class Reader {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "import { createHmac } from 'node:crypto'\n\n@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"yckr-request-method\") method, @FromHeader(\"x-amz-date\") date, @FromHeader(\"x-signature\") signature) {\n    const expected = createHmac('sha256', 'fixed-example-key').update(`${method}\\n${date}`).digest('hex')\n    return this.#verdict(method, expected, signature)\n  }\n\n  #verdict(method, expected, signature) {\n    if (signature !== expected) {\n      return null\n    }\n    return { user: method, roles: ['Reader'] }\n  }\n}\n",
        ),
        (
            "server/controllers/ObjectsController.js",
            "@RequestRoute(\"/objects\")\n@Allow(Reader)\nexport class ObjectsController {\n  static #ROUTE = 'x-route'\n\n  /** @returns {Response} */\n  @HeadRoute\n  headObject() {\n    return new Response(null, { headers: { 'content-length': '5368709120', [ObjectsController.#ROUTE]: 'head' } })\n  }\n\n  /** @returns {Response} */\n  @GetRoute\n  getObject() {\n    return new Response('whole', { headers: { [ObjectsController.#ROUTE]: 'get' } })\n  }\n\n  @PutRoute\n  putObject() {\n    return { stored: true }\n  }\n\n  @DeleteRoute\n  deleteObject() {\n    return { removed: true }\n  }\n}\n",
        ),
        (
            "server/controllers/PlainController.js",
            "@RequestRoute(\"/plain\")\n@Allow(Reader)\nexport class PlainController {\n  /** @returns {Response} */\n  @GetRoute\n  getPlain() {\n    return new Response('plain body', { headers: { 'x-route': 'get' } })\n  }\n}\n",
        ),
    ];

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn write(root: &Path) {
        for (relative, source) in Self::FILES {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
    }

    fn request(method: &str, path: &str, signature: &str, extra: &str) -> String {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nx-amz-date: {}\r\nx-signature: {signature}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n",
            Self::DATE
        )
    }

    async fn answers(requests: &[String]) -> Vec<String> {
        let root = tempfile::tempdir().expect("project");
        Self::write(root.path());
        JsonHttp::exchange_all(root.path(), requests).await
    }

    fn header_values<'answer>(head: &'answer str, name: &str) -> Vec<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
            .collect()
    }

    fn split(answer: &str) -> (&str, &str) {
        answer.split_once("\r\n\r\n").expect("HTTP answer")
    }
}

#[tokio::test]
async fn a_head_route_answers_head_with_its_own_length_and_no_body() {
    if !HeadProject::node_is_available() {
        return;
    }
    let requests = [HeadProject::request(
        "HEAD",
        "/objects",
        HeadProject::SIGNED_HEAD,
        "",
    )];
    let answers = HeadProject::answers(&requests).await;
    let (head, body) = HeadProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(HeadProject::header_values(head, "x-route"), ["head"]);
    assert_eq!(
        HeadProject::header_values(head, "content-length"),
        [HeadProject::FIVE_GIB]
    );
    assert_eq!(body, "");
}

#[tokio::test]
async fn without_a_head_route_head_runs_the_get_method() {
    if !HeadProject::node_is_available() {
        return;
    }
    let requests = [HeadProject::request(
        "HEAD",
        "/plain",
        HeadProject::SIGNED_HEAD,
        "",
    )];
    let answers = HeadProject::answers(&requests).await;
    let (head, body) = HeadProject::split(&answers[0]);
    assert!(head.starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert_eq!(HeadProject::header_values(head, "x-route"), ["get"]);
    assert_eq!(body, "");
}

#[tokio::test]
async fn the_identity_class_sees_the_real_request_method() {
    if !HeadProject::node_is_available() {
        return;
    }
    let requests = [
        HeadProject::request("HEAD", "/objects", HeadProject::SIGNED_HEAD, ""),
        HeadProject::request("PUT", "/objects", HeadProject::SIGNED_PUT, ""),
        HeadProject::request("DELETE", "/objects", HeadProject::SIGNED_DELETE, ""),
        HeadProject::request("GET", "/objects", HeadProject::SIGNED_GET, ""),
        HeadProject::request("PUT", "/objects", HeadProject::SIGNED_GET, ""),
    ];
    let answers = HeadProject::answers(&requests).await;
    assert!(answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
    assert!(answers[1].starts_with("HTTP/1.1 200"), "{}", answers[1]);
    assert!(answers[2].starts_with("HTTP/1.1 200"), "{}", answers[2]);
    assert!(answers[3].starts_with("HTTP/1.1 200"), "{}", answers[3]);
    assert!(!answers[4].starts_with("HTTP/1.1 200"), "{}", answers[4]);
}

#[tokio::test]
async fn a_request_method_header_from_the_client_is_replaced() {
    if !HeadProject::node_is_available() {
        return;
    }
    let requests = [HeadProject::request(
        "GET",
        "/objects",
        HeadProject::SIGNED_HEAD,
        "yckr-request-method: HEAD\r\n",
    )];
    let answers = HeadProject::answers(&requests).await;
    assert!(!answers[0].starts_with("HTTP/1.1 200"), "{}", answers[0]);
}
