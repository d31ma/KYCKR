use super::JobSettings;
use kyckr_files::settings::SettingFailure;
use serde_json::Value;
use yckr_core::failure::Failure;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobListSettings {
    pub admin_role: Option<String>,
    pub title_field: Option<String>,
}

impl JobListSettings {
    const ADMIN_POINTER: &'static str = "/yon/handlers/jobs/adminrole";
    const ADMIN_PROPERTY: &'static str = "handlers.jobs.adminrole";
    const TITLE_POINTER: &'static str = "/yon/handlers/jobs/titlefield";
    const TITLE_PROPERTY: &'static str = "handlers.jobs.titlefield";
    const RULE: &'static str = "must be a name written as text, and not empty.";

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        Ok(Self {
            admin_role: Self::name(document, Self::ADMIN_POINTER, Self::ADMIN_PROPERTY)?,
            title_field: Self::name(document, Self::TITLE_POINTER, Self::TITLE_PROPERTY)?,
        })
    }

    fn name(document: &Value, pointer: &str, property: &str) -> Result<Option<String>, Failure> {
        document
            .pointer(pointer)
            .map(|value| Self::text(value, property))
            .transpose()
    }

    fn text(value: &Value, property: &str) -> Result<String, Failure> {
        value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| SettingFailure::build(JobSettings::CODE, property, Self::RULE))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobListSettings;
    use serde_json::{Value, json};

    fn read(jobs: &Value) -> Result<JobListSettings, String> {
        let document = json!({ "yon": { "handlers": { "jobs": jobs } } });
        JobListSettings::from_document(&document).map_err(|failure| failure.to_string())
    }

    #[test]
    fn nobody_is_an_admin_and_no_field_is_a_title_by_default() {
        assert_eq!(read(&json!({})), Ok(JobListSettings::default()));
    }

    #[test]
    fn the_admin_role_and_the_title_field_are_read() {
        let settings = read(&json!({ "adminrole": "Admin", "titlefield": "title" }));
        let settings = settings.expect("settings");
        assert_eq!(settings.admin_role.as_deref(), Some("Admin"));
        assert_eq!(settings.title_field.as_deref(), Some("title"));
    }

    #[test]
    fn an_admin_role_that_is_empty_or_not_text_is_refused() {
        for wrong in [json!(""), json!(true), json!(["Admin"]), Value::Null] {
            let text = read(&json!({ "adminrole": wrong })).expect_err("refused");
            assert!(text.contains("KY2230"), "{text}");
            assert!(text.contains("handlers.jobs.adminrole"), "{text}");
        }
    }
}
