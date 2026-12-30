use crate::old_setting_names::OldSettingNames;
use crate::server_test_results::ServerTestResults;
use crate::server_test_runner::ServerTestRunner;
use crate::server_test_units::ServerTestUnits;
use crate::test_database::TestDatabase;
use crate::test_profiles::TestProfiles;
use kyckr::{Failure, SimplerForms};
use std::path::Path;
use yckr_cli::ProjectRoot;
use yckr_cli::test_output::TestOutput;
use yckr_source::application::ServerOverrides;

pub struct ServerTestCommand;

impl ServerTestCommand {
    const NO_UNITS: &'static str =
        "No test units found. Place <Name>Test.<ext> under server/tests.";

    pub async fn execute(
        project: &Path,
        coverage: bool,
        profiles: &[String],
    ) -> Result<(), Failure> {
        let resolved = ProjectRoot::resolve(project)?;
        let project = resolved.as_path();
        eprint!("{}", SimplerForms::report(project));
        OldSettingNames::warn(project);
        let units = ServerTestUnits::check(project)?;
        let overrides = TestProfiles::overrides(project, profiles);
        Self::run_units(&units, coverage, &overrides).await
    }

    async fn run_units(
        units: &ServerTestUnits<'_>,
        coverage: bool,
        overrides: &ServerOverrides,
    ) -> Result<(), Failure> {
        if units.paths().is_empty() {
            println!("{}", Self::NO_UNITS);
            return Ok(());
        }
        TestDatabase::warn(units.project(), overrides);
        let mut results = ServerTestResults::new(TestOutput::Terminal);
        ServerTestRunner::run(units, overrides, &mut results).await?;
        results.finish(units.project(), coverage)
    }
}
