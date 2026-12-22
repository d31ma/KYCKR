use crate::settings::{LocalFolder, SettingFailure, SwitchSetting};
use serde_json::Value;
use std::path::PathBuf;
use yckr_core::failure::Failure;

pub struct FileRoot {
    pub folder: PathBuf,
    pub inline: bool,
    pub mount_later: bool,
    pub active_types: bool,
}

impl FileRoot {
    pub const CODE: u16 = 2211;
    const INLINE: &'static str = "inline";
    const MOUNT_LATER: &'static str = "mountlater";
    const ACTIVE_TYPES: &'static str = "activetypes";

    pub fn from_entry(name: &str, entry: &Value) -> Result<Self, Failure> {
        Self::check_name(name)?;
        let folder = Self::folder_value(name, entry)?;
        let mount_later = Self::switch(name, Self::MOUNT_LATER).read(entry)?;
        Ok(Self {
            folder: Self::read_folder(name, folder, mount_later)?,
            inline: Self::switch(name, Self::INLINE).read(entry)?,
            mount_later,
            active_types: Self::switch(name, Self::ACTIVE_TYPES).read(entry)?,
        })
    }

    fn read_folder(name: &str, folder: &Value, mount_later: bool) -> Result<PathBuf, Failure> {
        if mount_later {
            return Self::folder_reader(name).read_later(folder);
        }
        Self::folder_reader(name).read(folder)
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

    fn switch(name: &str, key: &str) -> SwitchSetting {
        SwitchSetting {
            pointer: format!("/{key}"),
            property: format!("handlers.files.{name}.{key}"),
            code: Self::CODE,
        }
    }
}
