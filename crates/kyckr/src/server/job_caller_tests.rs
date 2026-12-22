use super::job_caller::JobCaller;
use kyckr_jobs::records::JobViewer;
use serde_json::{Value, json};
use yckr_core::plan::Route;
use yckr_core::route_access::RouteAccess;

struct JobCallerTests;

impl JobCallerTests {
    fn viewer(access: RouteAccess, identity: &Value, admin_role: Option<&str>) -> JobViewer {
        let route = Route {
            access,
            ..Route::default()
        };
        JobCaller::new(&route, Some(identity)).viewer(admin_role)
    }
}

#[test]
fn a_signed_in_caller_sees_their_own_jobs_by_id_before_user() {
    let both = json!({"id": "u-7", "user": "ada", "roles": ["Admin"]});
    let viewer = JobCallerTests::viewer(RouteAccess::SignedIn, &both, None);
    assert_eq!(viewer, JobViewer::Owner(String::from("id:u-7")));
}

#[test]
fn an_id_and_a_user_with_the_same_text_are_two_owners() {
    let id = JobCallerTests::viewer(RouteAccess::SignedIn, &json!({"id": "ada"}), None);
    let user = JobCallerTests::viewer(RouteAccess::SignedIn, &json!({"user": "ada"}), None);
    assert_ne!(id, user);
}

#[test]
fn two_users_that_differ_only_by_a_space_are_two_owners() {
    let plain = JobCallerTests::viewer(RouteAccess::SignedIn, &json!({"user": "ada"}), None);
    let spaced = JobCallerTests::viewer(RouteAccess::SignedIn, &json!({"user": "ada "}), None);
    assert_ne!(plain, spaced);
}

#[test]
fn only_the_declared_admin_role_sees_all_on_a_signed_in_route() {
    let boss = json!({"user": "boss", "roles": ["Admin"]});
    let all = JobCallerTests::viewer(RouteAccess::SignedIn, &boss, Some("Admin"));
    assert_eq!(all, JobViewer::Everyone);
    let other = JobCallerTests::viewer(RouteAccess::SignedIn, &boss, Some("Owner"));
    assert_eq!(other, JobViewer::Owner(String::from("user:boss")));
}

#[test]
fn a_role_route_still_shows_every_job() {
    let access = RouteAccess::Allow(vec![String::from("Editor")]);
    let viewer = JobCallerTests::viewer(access, &json!({"roles": ["Editor"]}), None);
    assert_eq!(viewer, JobViewer::Everyone);
}

#[test]
fn a_name_or_an_empty_id_is_no_owner() {
    for identity in [
        json!({"name": "Ada"}),
        json!({"id": " "}),
        json!({"id": null}),
    ] {
        let viewer = JobCallerTests::viewer(RouteAccess::SignedIn, &identity, None);
        assert_eq!(viewer, JobViewer::Nobody);
    }
}
