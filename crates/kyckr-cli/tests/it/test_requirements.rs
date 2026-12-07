use std::path::Path;
use yckr_core::test_profile::TestProfile;

pub(crate) struct TestRequirements;

impl TestRequirements {
    const STORAGE: &'static str = "storage";

    pub(crate) fn storage() -> bool {
        Self::profile().require_toolchains(Self::STORAGE)
    }

    fn profile() -> TestProfile {
        TestProfile::load(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|error| panic!("{error}"))
    }
}
