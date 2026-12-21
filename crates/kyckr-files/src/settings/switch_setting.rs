use super::SettingFailure;
use serde_json::Value;
use yckr_core::failure::Failure;

pub struct SwitchSetting {
    pub pointer: String,
    pub property: String,
    pub code: u16,
}

impl SwitchSetting {
    pub fn read(&self, document: &Value) -> Result<bool, Failure> {
        document
            .pointer(&self.pointer)
            .map_or(Ok(false), |value| self.parse(value))
    }

    fn parse(&self, value: &Value) -> Result<bool, Failure> {
        value.as_bool().ok_or_else(|| {
            SettingFailure::build(self.code, &self.property, "must be true or false.")
        })
    }
}
