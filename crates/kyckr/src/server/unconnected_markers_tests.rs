use super::unconnected_markers::UnconnectedMarkers;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;

fn route(parameters: Vec<RouteParameter>) -> Route {
    Route {
        verb: String::from("POST"),
        method: String::from("sendReport"),
        pattern: Some(String::from("/reports")),
        parameters,
        ..Route::default()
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

fn assert_refused(route: &Route, marker: &str) {
    let text = refusal_text(route);
    assert!(text.contains("KY2214"), "{text}");
    assert!(text.contains(marker), "{text}");
    assert!(text.contains("sendReport"), "{text}");
}

#[test]
fn a_plain_route_is_accepted() {
    let plain = route(vec![parameter(ParameterSource::Body)]);
    assert!(UnconnectedMarkers::check([&plain]).is_ok());
}

#[test]
fn a_body_file_route_is_accepted() {
    let body_file = route(vec![parameter(ParameterSource::BodyFile)]);
    assert!(UnconnectedMarkers::check([&body_file]).is_ok());
}

#[test]
fn a_file_answer_route_is_accepted() {
    let file_answer = Route {
        file_answer: Some(String::from("reports")),
        ..route(Vec::new())
    };
    assert!(UnconnectedMarkers::check([&file_answer]).is_ok());
}

#[test]
fn a_changes_outgoing_hosts_route_is_no_longer_refused() {
    let changes = Route {
        changes_outgoing_hosts: Some(String::from("partners")),
        ..route(Vec::new())
    };
    assert!(UnconnectedMarkers::check([&changes]).is_ok());
}

#[test]
fn starts_job_and_stops_job_routes_are_no_longer_refused_here() {
    let starts = Route {
        starts_job: Some(String::from("mirror")),
        ..route(Vec::new())
    };
    let stops = Route {
        stops_job: Some(String::from("mirror")),
        ..route(Vec::new())
    };
    assert!(UnconnectedMarkers::check([&starts, &stops]).is_ok());
}

#[test]
fn a_from_jobs_parameter_is_refused_and_named() {
    assert_refused(&route(vec![parameter(ParameterSource::Jobs)]), "@FromJobs");
}
