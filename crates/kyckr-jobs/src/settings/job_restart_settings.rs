use super::JobSettings;
use kyckr_files::settings::{NumberRule, WholeNumber};
use serde_json::Value;
use yckr_core::failure::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRestartSettings {
    pub most: u64,
}

impl JobRestartSettings {
    pub const MOST: NumberRule = NumberRule {
        pointer: "/yon/handlers/jobs/mostrestarts",
        property: "handlers.jobs.mostrestarts",
        smallest: 1,
        largest: 100_000,
        default: 5,
        code: JobSettings::CODE,
    };

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        Ok(Self {
            most: WholeNumber::read(document, &Self::MOST)?,
        })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobRestartSettings;
    use serde_json::{Value, json};

    fn read(jobs: &Value) -> Result<u64, String> {
        let document = json!({ "yon": { "handlers": { "jobs": jobs } } });
        JobRestartSettings::from_document(&document)
            .map(|settings| settings.most)
            .map_err(|failure| failure.to_string())
    }

    #[test]
    fn a_job_restarts_5_times_by_default() {
        assert_eq!(read(&json!({})), Ok(5));
    }

    #[test]
    fn the_most_restarts_are_read() {
        assert_eq!(read(&json!({ "mostrestarts": 1 })), Ok(1));
        assert_eq!(read(&json!({ "mostrestarts": 100_000 })), Ok(100_000));
    }

    #[test]
    fn most_restarts_out_of_range_or_not_a_number_are_refused() {
        for wrong in [json!(0), json!(100_001), json!("5"), json!(1.5)] {
            let text = read(&json!({ "mostrestarts": wrong })).expect_err("refused");
            assert!(text.contains("KY2230"), "{text}");
            assert!(text.contains("handlers.jobs.mostrestarts"), "{text}");
        }
    }
}
