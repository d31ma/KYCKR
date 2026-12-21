use crate::KyckrCode;
use yckr_core::failure::{Failure, diagnostic};

pub struct SettingFailure;

impl SettingFailure {
    #[must_use]
    pub fn build(code: u16, property: &str, rule: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(code),
            format!("{property} {rule}"),
            Some(format!("Correct {property} in server/application.json.")),
            None,
        ))
    }
}
