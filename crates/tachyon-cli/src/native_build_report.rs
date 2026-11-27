use tachyon_core::NativeBuildResult;
use yckr_contracts::NativeTarget;

pub(crate) struct NativeBuildReport;

impl NativeBuildReport {
    pub(crate) fn print(native: NativeTarget, result: &NativeBuildResult) {
        println!(
            "Built {} app hosting {} routes to {} ({}) compiled={} reused={}",
            yckr_core::native_companion::native_target_directory(native),
            result.route_count(),
            result.application_bundle().display(),
            result.sha256(),
            result.compiled_routes(),
            result.reused_routes()
        );
        result.notes().iter().for_each(|note| println!("{note}"));
    }
}
