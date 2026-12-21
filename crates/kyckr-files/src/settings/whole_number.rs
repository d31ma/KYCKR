use super::{NumberRule, SettingFailure};
use serde_json::Value;
use yckr_core::failure::Failure;

pub struct WholeNumber;

impl WholeNumber {
    pub fn read(document: &Value, rule: &NumberRule) -> Result<u64, Failure> {
        document
            .pointer(rule.pointer)
            .map_or(Ok(rule.default), |value| Self::parse(value, rule))
    }

    fn parse(value: &Value, rule: &NumberRule) -> Result<u64, Failure> {
        value
            .as_u64()
            .filter(|number| (rule.smallest..=rule.largest).contains(number))
            .ok_or_else(|| Self::invalid(rule))
    }

    fn invalid(rule: &NumberRule) -> Failure {
        SettingFailure::build(
            rule.code,
            rule.property,
            &format!(
                "must be a whole number from {} to {}; without it the value is {}.",
                rule.smallest, rule.largest, rule.default
            ),
        )
    }
}
