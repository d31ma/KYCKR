use crate::settings::{LocalFolder, SettingFailure, SwitchSetting};
use serde_json::Value;
use std::path::PathBuf;
use yckr_core::failure::Failure;

pub struct FileRoot {
    pub folder: PathBuf,
    pub inline: bool,
}

impl FileRoot {
    pub const CODE: u16 = 2211;

    pub fn from_entry(name: &str, entry: &Value) -> Result<Self, Failure> {
        Self::check_name(name)?;
        let folder = Self::folder_value(name, entry)?;
        Ok(Self {
            folder: Self::folder_reader(name).read(folder)?,
            inline: Self::inline_switch(name).read(entry)?,
        })
    }

    fn check_name(name: &str) -> Result<(), Failure> {
        Self::check_not_empty(name)?;
        Self::check_plain_bytes(name)
    }

    fn check_not_empty(name: &str) -> Result<(), Failure> {
        if name.is_empty() {
            return Err(Self::bad_name(name));
        }
        Ok(())
    }

    fn check_plain_bytes(name: &str) -> Result<(), Failure> {
        if name.bytes().all(Self::is_plain_byte) {
            return Ok(());
        }
        Err(Self::bad_name(name))
    }

    fn bad_name(name: &str) -> Failure {
        SettingFailure::build(
            Self::CODE,
            &format!("handlers.files.{name}"),
            "must have a name of lowercase letters and digits only.",
        )
    }

    fn is_plain_byte(byte: u8) -> bool {
        byte.is_ascii_lowercase() || byte.is_ascii_digit()
    }

    fn folder_value<'entry>(name: &str, entry: &'entry Value) -> Result<&'entry Value, Failure> {
        entry.get("folder").ok_or_else(|| {
            SettingFailure::build(
                Self::CODE,
                &format!("handlers.files.{name}.folder"),
                "is missing.",
            )
        })
    }

    fn folder_reader(name: &str) -> LocalFolder {
        LocalFolder {
            property: format!("handlers.files.{name}.folder"),
            code: Self::CODE,
        }
    }

    fn inline_switch(name: &str) -> SwitchSetting {
        SwitchSetting {
            pointer: String::from("/inline"),
            property: format!("handlers.files.{name}.inline"),
            code: Self::CODE,
        }
    }
}
