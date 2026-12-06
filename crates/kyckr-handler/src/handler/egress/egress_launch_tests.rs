use super::EgressLaunch;
use std::ffi::OsStr;

#[test]
fn the_egress_launcher_accepts_a_binary_named_ty() {
    assert!(EgressLaunch::accepts_launcher(OsStr::new("ty")));
}

#[test]
fn the_egress_launcher_accepts_a_binary_named_kyckr() {
    assert!(EgressLaunch::accepts_launcher(OsStr::new("kyckr")));
}

#[test]
fn the_egress_launcher_refuses_a_binary_with_any_other_name() {
    assert!(!EgressLaunch::accepts_launcher(OsStr::new("kwyckr")));
}
