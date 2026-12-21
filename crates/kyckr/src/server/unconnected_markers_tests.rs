use super::unconnected_markers::UnconnectedMarkers;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;

fn route(verb: &str, parameters: Vec<RouteParameter>, file_answer: Option<String>) -> Route {
    Route {
        verb: String::from(verb),
        method: String::from("sendReport"),
        streaming: false,
        socket: None,
        takes_request: false,
        pattern: Some(String::from("/reports")),
        status: None,
        parameters,
        returns: String::new(),
        documentation: String::new(),
        return_shape: Shape::Any,
        error_responses: Vec::new(),
        dispatcher: false,
        access: yckr_core::route_access::RouteAccess::Public,
        file_answer,
    }
}

fn parameter(source: ParameterSource) -> RouteParameter {
    RouteParameter {
        source,
        name: String::from("upload"),
        code_name: String::from("upload"),
        type_text: String::new(),
        shape: Shape::Any,
    }
}

fn refusal_text(route: &Route) -> String {
    UnconnectedMarkers::check([route])
        .expect_err("refused")
        .to_string()
}

#[test]
fn a_plain_route_is_accepted() {
    let plain = route("POST", vec![parameter(ParameterSource::Body)], None);
    assert!(UnconnectedMarkers::check([&plain]).is_ok());
}

#[test]
fn a_head_route_is_refused_and_named() {
    let text = refusal_text(&route("HEAD", Vec::new(), None));
    assert!(text.contains("KY2214"), "{text}");
    assert!(text.contains("@HeadRoute"), "{text}");
    assert!(text.contains("sendReport"), "{text}");
}

#[test]
fn a_file_answer_route_is_refused_and_named() {
    let text = refusal_text(&route("GET", Vec::new(), Some(String::from("reports"))));
    assert!(text.contains("KY2214"), "{text}");
    assert!(text.contains("@FileAnswer"), "{text}");
}

#[test]
fn a_body_file_parameter_is_refused_and_named() {
    let text = refusal_text(&route(
        "POST",
        vec![parameter(ParameterSource::BodyFile)],
        None,
    ));
    assert!(text.contains("KY2214"), "{text}");
    assert!(text.contains("@FromBodyFile"), "{text}");
}
