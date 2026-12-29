use kyckr::{ApplicationConfig, KyckrCode};
use serde_json::Value;
use std::path::Path;
use yckr_source::application::ServerOverrides;

pub struct TestDatabase;

impl TestDatabase {
    const CODE: u16 = 2243;
    const LOCATION: &'static str = "/yon/datasource/url";
    const IN_MEMORY: &'static str = "sqlite::memory:";
    const MESSAGE: &'static str = "The test units use the database of server/application.json, and the rows they write stay there. Set another datasource.url in the test profile, for example in server/application.test.json.";

    pub fn warn(project: &Path, overrides: &ServerOverrides) {
        Self::print(Self::is_shared(project, overrides));
    }

    fn print(shared: bool) {
        if shared {
            eprintln!(
                "warning[{}]: {}",
                KyckrCode::from_number(Self::CODE),
                Self::MESSAGE
            );
        }
    }

    fn is_shared(project: &Path, overrides: &ServerOverrides) -> bool {
        Self::location(project, overrides).is_some_and(|tested| {
            Self::location(project, &ServerOverrides::default()).as_ref() == Some(&tested)
        })
    }

    fn location(project: &Path, overrides: &ServerOverrides) -> Option<String> {
        let application = ApplicationConfig::load_for_server(project, overrides).ok()?;
        let settings: Value = serde_json::from_str(application.handler_json()?).ok()?;
        let location = settings.pointer(Self::LOCATION)?.as_str()?;
        (location != Self::IN_MEMORY).then(|| location.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::TestDatabase;
    use crate::test_profiles::TestProfiles;
    use std::error::Error;
    use std::fs;

    type TestResult = Result<(), Box<dyn Error>>;

    struct SettingsFiles;

    impl SettingsFiles {
        const BASE: &'static str = "application.json";
        const PROFILE: &'static str = "application.test.json";
        const SERVED: &'static str = "sqlite:///data/shop.db";
        const TESTED: &'static str = "sqlite:///data/tests.db";
        const MEMORY: &'static str = "sqlite::memory:";
        const NO_LOCATION: &'static str = r#"{"datasource":{"logcalls":true}}"#;

        fn with_url(url: &str) -> String {
            serde_json::json!({ "datasource": { "driver": "sqlite", "url": url } }).to_string()
        }

        fn share(files: &[(&str, &str)]) -> Result<bool, Box<dyn Error>> {
            let project = tempfile::tempdir()?;
            let server = project.path().join("server");
            fs::create_dir_all(&server)?;
            for (name, text) in files {
                fs::write(server.join(name), text)?;
            }
            let overrides = TestProfiles::overrides(project.path(), &[]);
            Ok(TestDatabase::is_shared(project.path(), &overrides))
        }
    }

    #[test]
    fn a_run_without_a_test_profile_shares_the_database() -> TestResult {
        assert!(SettingsFiles::share(&[(
            SettingsFiles::BASE,
            &SettingsFiles::with_url(SettingsFiles::SERVED)
        )])?);
        Ok(())
    }

    #[test]
    fn a_test_profile_that_keeps_the_location_shares_the_database() -> TestResult {
        assert!(SettingsFiles::share(&[
            (
                SettingsFiles::BASE,
                &SettingsFiles::with_url(SettingsFiles::SERVED)
            ),
            (SettingsFiles::PROFILE, SettingsFiles::NO_LOCATION),
        ])?);
        Ok(())
    }

    #[test]
    fn a_test_profile_with_another_location_does_not_share_it() -> TestResult {
        assert!(!SettingsFiles::share(&[
            (
                SettingsFiles::BASE,
                &SettingsFiles::with_url(SettingsFiles::SERVED)
            ),
            (
                SettingsFiles::PROFILE,
                &SettingsFiles::with_url(SettingsFiles::TESTED)
            ),
        ])?);
        Ok(())
    }

    #[test]
    fn a_database_in_memory_keeps_no_rows() -> TestResult {
        assert!(!SettingsFiles::share(&[(
            SettingsFiles::BASE,
            &SettingsFiles::with_url(SettingsFiles::MEMORY)
        )])?);
        Ok(())
    }

    #[test]
    fn a_project_without_a_database_shares_nothing() -> TestResult {
        assert!(!SettingsFiles::share(&[])?);
        assert!(!SettingsFiles::share(&[(SettingsFiles::BASE, "{}")])?);
        Ok(())
    }
}
