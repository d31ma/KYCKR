use std::path::Path;
use yckr_source::application::ServerOverrides;

pub struct TestProfiles;

impl TestProfiles {
    const DEFAULT_PROFILE: &'static str = "test";
    const DEFAULT_FILE: &'static str = "server/application.test.json";

    #[must_use]
    pub fn overrides(project: &Path, chosen: &[String]) -> ServerOverrides {
        ServerOverrides {
            profiles: Self::profiles(project, chosen),
            ..ServerOverrides::default()
        }
    }

    fn profiles(project: &Path, chosen: &[String]) -> Vec<String> {
        if !chosen.is_empty() {
            return chosen.to_vec();
        }
        Self::default_profile(project)
    }

    fn default_profile(project: &Path) -> Vec<String> {
        let present = project.join(Self::DEFAULT_FILE).is_file();
        present
            .then(|| Self::DEFAULT_PROFILE.to_owned())
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::TestProfiles;
    use std::error::Error;
    use std::fs;

    type TestResult = Result<(), Box<dyn Error>>;

    #[test]
    fn a_test_run_uses_the_test_profile_when_its_file_exists() -> TestResult {
        let project = tempfile::tempdir()?;
        fs::create_dir_all(project.path().join("server"))?;
        fs::write(project.path().join("server/application.test.json"), "{}")?;
        let overrides = TestProfiles::overrides(project.path(), &[]);
        assert_eq!(overrides.profiles, vec!["test".to_owned()]);
        Ok(())
    }

    #[test]
    fn a_test_run_uses_no_profile_when_the_test_file_is_missing() -> TestResult {
        let project = tempfile::tempdir()?;
        let overrides = TestProfiles::overrides(project.path(), &[]);
        assert!(overrides.profiles.is_empty());
        Ok(())
    }

    #[test]
    fn chosen_profiles_win_in_their_order() -> TestResult {
        let project = tempfile::tempdir()?;
        let chosen = vec!["lambda".to_owned(), "local".to_owned()];
        let overrides = TestProfiles::overrides(project.path(), &chosen);
        assert_eq!(overrides.profiles, chosen);
        Ok(())
    }
}
