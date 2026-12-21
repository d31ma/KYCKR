use kyckr_files::settings::{NumberRule, SettingFailure, WholeNumber};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};
use yckr_core::failure::Failure;

pub struct JobSettings {
    pub folder: PathBuf,
    pub keep: u64,
}

impl JobSettings {
    pub const CODE: u16 = 2230;
    const FOLDER_POINTER: &'static str = "/yon/handlers/jobs/folder";
    const FOLDER_PROPERTY: &'static str = "handlers.jobs.folder";
    const DEFAULT_FOLDER: &'static str = "data/jobs";
    pub const KEEP: NumberRule = NumberRule {
        pointer: "/yon/handlers/jobs/keep",
        property: "handlers.jobs.keep",
        smallest: 1,
        largest: 100_000,
        default: 1000,
        code: Self::CODE,
    };

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        let text = document
            .pointer(Self::FOLDER_POINTER)
            .map_or(Ok(Self::DEFAULT_FOLDER), Self::text)?;
        Ok(Self {
            folder: Self::inside_project(text)?,
            keep: WholeNumber::read(document, &Self::KEEP)?,
        })
    }

    fn text(value: &Value) -> Result<&str, Failure> {
        value
            .as_str()
            .ok_or_else(|| Self::invalid("must be the text of a folder path."))
    }

    fn inside_project(text: &str) -> Result<PathBuf, Failure> {
        let path = Path::new(text);
        Self::check_not_empty(path)?;
        Self::check_plain_parts(path)?;
        Ok(path.to_path_buf())
    }

    fn check_not_empty(path: &Path) -> Result<(), Failure> {
        if path.as_os_str().is_empty() {
            return Err(Self::outside());
        }
        Ok(())
    }

    fn check_plain_parts(path: &Path) -> Result<(), Failure> {
        if path.components().all(Self::is_plain) {
            return Ok(());
        }
        Err(Self::outside())
    }

    fn outside() -> Failure {
        Self::invalid("must be a path inside the project, without .. and not absolute.")
    }

    fn is_plain(component: Component<'_>) -> bool {
        matches!(component, Component::Normal(_))
    }

    fn invalid(rule: &str) -> Failure {
        SettingFailure::build(Self::CODE, Self::FOLDER_PROPERTY, rule)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobSettings;
    use serde_json::{Value, json};
    use std::path::Path;
    use yckr_source::application::ApplicationConfig;

    fn document(jobs: &Value) -> Value {
        json!({ "yon": { "handlers": { "jobs": jobs } } })
    }

    fn refused(jobs: &Value, property: &str) {
        let text = JobSettings::from_document(&document(jobs))
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("KY2230"), "{text}");
        assert!(text.contains(property), "{text}");
    }

    #[test]
    fn the_defaults_are_data_jobs_and_1000() {
        let settings = JobSettings::from_document(&json!({})).expect("defaults");
        assert_eq!(settings.folder, Path::new("data/jobs"));
        assert_eq!(settings.keep, 1000);
    }

    #[test]
    fn keep_accepts_one_and_100000() {
        let small = JobSettings::from_document(&document(&json!({ "keep": 1 }))).expect("one");
        assert_eq!(small.keep, 1);
        let large =
            JobSettings::from_document(&document(&json!({ "keep": 100_000 }))).expect("largest");
        assert_eq!(large.keep, 100_000);
    }

    #[test]
    fn keep_refuses_zero_and_more() {
        refused(&json!({ "keep": 0 }), "handlers.jobs.keep");
        refused(&json!({ "keep": 100_001 }), "handlers.jobs.keep");
    }

    #[test]
    fn a_folder_inside_the_project_is_accepted() {
        let settings = JobSettings::from_document(&document(&json!({ "folder": "var/jobs" })))
            .expect("folder");
        assert_eq!(settings.folder, Path::new("var/jobs"));
    }

    #[test]
    fn an_absolute_folder_is_refused() {
        refused(&json!({ "folder": "/var/jobs" }), "handlers.jobs.folder");
    }

    #[test]
    fn a_folder_that_leaves_the_project_is_refused() {
        refused(&json!({ "folder": "../jobs" }), "handlers.jobs.folder");
    }

    #[test]
    fn an_empty_folder_is_refused() {
        refused(&json!({ "folder": "" }), "handlers.jobs.folder");
    }

    #[test]
    fn a_number_as_folder_is_refused() {
        refused(&json!({ "folder": 7 }), "handlers.jobs.folder");
    }

    #[test]
    fn the_application_file_accepts_the_jobs_settings_today() {
        let project = tempfile::tempdir().expect("project");
        std::fs::create_dir_all(project.path().join("server")).expect("server");
        std::fs::write(
            project.path().join("server/application.json"),
            r#"{"handlers":{"jobs":{"folder":"data/work","keep":5}}}"#,
        )
        .expect("application.json");
        let application = ApplicationConfig::load(project.path()).expect("application");
        let text = application.handler_json().expect("handler settings");
        let document: Value = serde_json::from_str(text).expect("document");
        let settings = JobSettings::from_document(&document).expect("jobs");
        assert_eq!(settings.folder, Path::new("data/work"));
        assert_eq!(settings.keep, 5);
    }
}
