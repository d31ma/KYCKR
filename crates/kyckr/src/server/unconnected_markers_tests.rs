use super::unconnected_markers::UnconnectedMarkers;
use std::fs;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;
use yckr_source::project::ProjectDiscovery;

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
    UnconnectedMarkers::check([route], &[])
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
    assert!(UnconnectedMarkers::check([&plain], &[]).is_ok());
}

#[test]
fn a_body_file_route_is_accepted() {
    let body_file = route(vec![parameter(ParameterSource::BodyFile)]);
    assert!(UnconnectedMarkers::check([&body_file], &[]).is_ok());
}

#[test]
fn a_file_answer_route_is_accepted() {
    let file_answer = Route {
        file_answer: Some(String::from("reports")),
        ..route(Vec::new())
    };
    assert!(UnconnectedMarkers::check([&file_answer], &[]).is_ok());
}

#[test]
fn a_changes_outgoing_hosts_route_is_no_longer_refused() {
    let changes = Route {
        changes_outgoing_hosts: Some(String::from("partners")),
        ..route(Vec::new())
    };
    assert!(UnconnectedMarkers::check([&changes], &[]).is_ok());
}

#[test]
fn a_starts_job_route_is_refused_and_named() {
    let starts = Route {
        starts_job: Some(String::from("mirror")),
        ..route(Vec::new())
    };
    assert_refused(&starts, "@StartsJob");
}

#[test]
fn a_stops_job_route_is_refused_and_named() {
    let stops = Route {
        stops_job: Some(String::from("mirror")),
        ..route(Vec::new())
    };
    assert_refused(&stops, "@StopsJob");
}

#[test]
fn a_from_jobs_parameter_is_refused_and_named() {
    assert_refused(&route(vec![parameter(ParameterSource::Jobs)]), "@FromJobs");
}

#[test]
fn a_job_worker_is_refused_and_named() {
    let root = tempfile::tempdir().expect("project");
    fs::create_dir_all(root.path().join("server/workers")).expect("workers");
    fs::write(
        root.path().join("server/workers/mirror.js"),
        "@Job({\"mostseconds\":60})\nexport class Handler {\n  static POST() {\n  }\n}\n",
    )
    .expect("worker");
    fs::create_dir_all(root.path().join("client/pages")).expect("pages");
    fs::write(root.path().join("client/pages/tac.html"), "<main></main>").expect("page");
    let project = ProjectDiscovery::discover(root.path()).expect("discovery");
    let text = UnconnectedMarkers::check([], project.jobs())
        .expect_err("refused")
        .to_string();
    assert!(text.contains("KY2214"), "{text}");
    assert!(text.contains("@Job"), "{text}");
    assert!(text.contains("server/workers/mirror.js"), "{text}");
}
