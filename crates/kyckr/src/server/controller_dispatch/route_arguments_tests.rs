use super::{Rejection, RouteArguments, RouteRequest};
use crate::route_types::ModelTable;
use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;

fn parameter(source: ParameterSource, name: &str, shape: Shape) -> RouteParameter {
    RouteParameter {
        source,
        name: name.to_owned(),
        code_name: name.to_owned(),
        type_text: String::new(),
        shape,
    }
}

fn route(parameters: Vec<RouteParameter>) -> Route {
    Route {
        verb: String::from("POST"),
        method: String::from("placeOrder"),
        streaming: false,
        socket: None,
        takes_request: false,
        pattern: Some(String::from("/orders/:shop")),
        status: None,
        parameters,
        returns: String::new(),
        documentation: String::new(),
        return_shape: Shape::Any,
        error_responses: Vec::new(),
        dispatcher: false,
        access: yckr_core::route_access::RouteAccess::Public,
        file_answer: None,
        changes_outgoing_hosts: None,
        starts_job: None,
        stops_job: None,
        clears_jobs: None,
    }
}

fn order_models() -> ModelTable {
    let root = tempfile::tempdir().expect("project");
    let models = root.path().join("server/models");
    std::fs::create_dir_all(&models).expect("models folder");
    std::fs::write(
        models.join("Line.ts"),
        "interface Line { sku: string; count: number }\n",
    )
    .expect("Line model");
    std::fs::write(
        models.join("Order.ts"),
        "interface Order { id: string; lines: Line[]; note?: string }\n",
    )
    .expect("Order model");
    ModelTable::read(root.path(), "ts").expect("model table")
}

fn order_body() -> RouteParameter {
    parameter(
        ParameterSource::Body,
        "order",
        Shape::Model(String::from("Order")),
    )
}

fn build(route: &Route, headers: &HeaderMap, body: &[u8]) -> Result<Vec<Value>, Value> {
    build_in("ts", route, headers, body)
}

fn build_in(
    extension: &str,
    route: &Route,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Vec<Value>, Value> {
    let parameters = BTreeMap::from([(String::from("shop"), String::from("42"))]);
    let request = RouteRequest {
        jobs: &std::collections::BTreeMap::new(),
        parameters: &parameters,
        query: Some("tag=a&tag=b"),
        headers,
        body,
        identity: None,
        body_file: None,
        extension,
    };
    RouteArguments::build(route, &request, &order_models()).map_err(|rejection| {
        let answer = rejection.handler_response("request-1");
        assert_eq!(answer.status, 400);
        let body = answer.body.expect("rejection body");
        serde_json::from_str(&body.data).expect("JSON rejection")
    })
}

fn refused(route: &Route, headers: &HeaderMap, body: &[u8]) -> Value {
    match build(route, headers, body) {
        Ok(arguments) => panic!("the request was accepted: {arguments:?}"),
        Err(refusal) => refusal,
    }
}

fn assert_hidden(refusal: &Value, secrets: &[&str]) {
    let text = refusal.to_string();
    for secret in secrets {
        assert!(!text.contains(secret), "{secret} is in {text}");
    }
}

#[test]
fn a_request_that_fits_becomes_typed_arguments() {
    let route = route(vec![
        parameter(ParameterSource::Path, "shop", Shape::Integer),
        parameter(
            ParameterSource::Query,
            "tag",
            Shape::List(Box::new(Shape::Text)),
        ),
        parameter(ParameterSource::Header, "X-Count", Shape::Integer),
        parameter(ParameterSource::Cookie, "theme", Shape::Text),
        order_body(),
    ]);
    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-count"),
        HeaderValue::from_static("3"),
    );
    headers.insert(COOKIE, HeaderValue::from_static("theme=dark; other=1"));
    let body = br#"{"id": "7", "lines": [{"sku": "a", "count": 2}]}"#;
    let arguments = build(&route, &headers, body).expect("arguments");
    assert_eq!(
        arguments,
        vec![
            json!(42),
            json!(["a", "b"]),
            json!(3),
            json!("dark"),
            json!({"id": "7", "lines": [{"sku": "a", "count": 2}]}),
        ]
    );
}

#[test]
fn a_body_with_an_undeclared_field_is_refused_without_naming_it() {
    let route = route(vec![order_body()]);
    for body in [
        br#"{"id": "7", "lines": [], "PRIVATE_SECRET": "hunter2"}"#.as_slice(),
        br#"{"id": "7", "lines": [{"sku": "a", "count": 1, "PRIVATE_SECRET": "hunter2"}]}"#,
    ] {
        let refusal = refused(&route, &HeaderMap::new(), body);
        assert_eq!(refusal["part"], json!("body"));
        assert!(
            refusal["error"]
                .as_str()
                .is_some_and(|error| error.contains("a field not declared in")),
            "{refusal}"
        );
        assert_hidden(&refusal, &["PRIVATE_SECRET", "hunter2"]);
    }
}

#[test]
fn a_body_value_that_does_not_fit_is_refused_without_echoing_it() {
    let route = route(vec![order_body()]);
    let body = br#"{"id": "7", "lines": [{"sku": "a", "count": "card 4111 1111 1111 1111"}]}"#;
    let refusal = refused(&route, &HeaderMap::new(), body);
    assert_eq!(
        refusal,
        json!({
            "error": "The request body does not fit: 'body.lines[0].count' must be a number.",
            "part": "body",
            "field": "",
        })
    );
    let required = refused(&route, &HeaderMap::new(), br#"{"lines": []}"#);
    assert_eq!(
        required["error"],
        json!("The request body does not fit: 'body.id' is required.")
    );
}

#[test]
fn a_body_that_is_not_json_or_is_missing_is_refused_without_echoing_it() {
    let route = route(vec![order_body()]);
    let broken = refused(&route, &HeaderMap::new(), b"{\"id\": \"hunter2\"");
    assert_eq!(
        broken["error"],
        json!("The request body is not valid JSON.")
    );
    assert_hidden(&broken, &["hunter2"]);
    let missing = refused(&route, &HeaderMap::new(), b"");
    assert_eq!(missing["error"], json!("The request body is required."));
}

#[test]
fn a_header_or_cookie_that_does_not_fit_is_refused_without_echoing_its_value() {
    let route = route(vec![
        parameter(ParameterSource::Header, "Authorization", Shape::Integer),
        parameter(ParameterSource::Cookie, "session", Shape::Integer),
    ]);
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_static("Bearer secret-token-123"),
    );
    headers.insert(
        COOKIE,
        HeaderValue::from_static("session=cookie-secret-456"),
    );
    let header = refused(&route, &headers, b"");
    assert_eq!(
        header,
        json!({
            "error": "The header value 'Authorization' must be a whole number.",
            "part": "header",
            "field": "Authorization",
        })
    );
    headers.insert(AUTHORIZATION, HeaderValue::from_static("7"));
    let cookie = refused(&route, &headers, b"");
    assert_eq!(cookie["part"], json!("cookie"));
    assert_eq!(cookie["field"], json!("session"));
    assert_hidden(&cookie, &["cookie-secret-456"]);
}

#[test]
fn a_number_outside_its_declared_type_is_refused_in_every_language_with_widths() {
    for (extension, type_text, sent, range) in [
        ("go", "uint64", "-1", "0 to 18446744073709551615"),
        ("rs", "u8", "256", "0 to 255"),
        ("cs", "ulong", "-1", "0 to 18446744073709551615"),
        ("fs", "uint64", "-1", "0 to 18446744073709551615"),
        ("java", "byte", "300", "-128 to 127"),
        ("groovy", "short", "70000", "-32768 to 32767"),
        ("kt", "Int", "4294967297", "-2147483648 to 2147483647"),
        ("hpp", "std::uint32_t", "-1", "0 to 4294967295"),
    ] {
        let mut count = parameter(ParameterSource::Header, "X-Count", Shape::Integer);
        count.type_text = type_text.to_owned();
        let headers = HeaderMap::from_iter([(
            HeaderName::from_static("x-count"),
            HeaderValue::from_static(sent),
        )]);
        assert_eq!(
            build_in(extension, &route(vec![count]), &headers, b""),
            Err(json!({
                "error": format!("The header value 'X-Count' must be a whole number from {range}."),
                "part": "header",
                "field": "X-Count",
            })),
            "{extension} {type_text}"
        );
    }
}

#[test]
fn a_missing_required_value_names_its_part() {
    let route = route(vec![
        parameter(ParameterSource::Header, "X-Count", Shape::Integer),
        parameter(
            ParameterSource::Cookie,
            "theme",
            Shape::Optional(Box::new(Shape::Text)),
        ),
    ]);
    let refusal = refused(&route, &HeaderMap::new(), b"");
    assert_eq!(
        refusal,
        json!({
            "error": "The header value 'X-Count' is required.",
            "part": "header",
            "field": "X-Count",
        })
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-count"),
        HeaderValue::from_static("1"),
    );
    assert_eq!(
        build(&route, &headers, b""),
        Ok(vec![json!(1), Value::Null])
    );
}

fn identity_models() -> ModelTable {
    let root = tempfile::tempdir().expect("project");
    let models = root.path().join("server/models");
    std::fs::create_dir_all(&models).expect("models folder");
    std::fs::write(
        models.join("Identity.ts"),
        "interface Identity { user: string; roles: string[] }\n",
    )
    .expect("Identity model");
    ModelTable::read(root.path(), "ts").expect("model table")
}

fn identity_route() -> Route {
    route(vec![
        parameter(
            ParameterSource::Identity,
            "caller",
            Shape::Model(String::from("Identity")),
        ),
        parameter(ParameterSource::Path, "shop", Shape::Integer),
    ])
}

fn build_with_identity(identity: Option<&Value>) -> Result<Vec<Value>, Rejection> {
    let parameters = BTreeMap::from([(String::from("shop"), String::from("42"))]);
    let headers = HeaderMap::new();
    let request = RouteRequest {
        jobs: &std::collections::BTreeMap::new(),
        parameters: &parameters,
        query: None,
        headers: &headers,
        body: b"",
        identity,
        body_file: None,
        extension: "ts",
    };
    RouteArguments::build(&identity_route(), &request, &identity_models())
}

async fn server_error_text(rejection: &Rejection) -> String {
    let response = rejection.response("/orders/_shop");
    assert_eq!(
        response.status(),
        axum::http::StatusCode::INTERNAL_SERVER_ERROR
    );
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("answer body");
    String::from_utf8(bytes.to_vec()).expect("text answer")
}

#[test]
fn an_identity_that_fits_its_model_becomes_the_argument() {
    let identity = json!({"user": "ada", "roles": ["Admin"]});
    let Ok(arguments) = build_with_identity(Some(&identity)) else {
        panic!("the identity was refused");
    };
    assert_eq!(arguments, vec![identity.clone(), json!(42)]);
}

#[tokio::test]
async fn an_identity_that_does_not_fit_its_model_is_a_server_error_without_its_values() {
    let identity = json!({"user": "ada", "roles": ["Admin"], "secret": "hunter2"});
    let rejection = build_with_identity(Some(&identity)).expect_err("refused identity");
    let text = server_error_text(&rejection).await;
    assert!(
        text.starts_with("Handler execution failed. Reference: "),
        "{text}"
    );
    for value in ["ada", "Admin", "secret", "hunter2"] {
        assert!(!text.contains(value), "{value} is in {text}");
    }
}

#[tokio::test]
async fn a_missing_identity_is_a_server_error_not_a_bad_request() {
    let rejection = build_with_identity(None).expect_err("missing identity");
    let text = server_error_text(&rejection).await;
    assert!(
        text.starts_with("Handler execution failed. Reference: "),
        "{text}"
    );
}
