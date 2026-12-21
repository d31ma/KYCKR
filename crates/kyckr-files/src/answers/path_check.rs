use super::FileRefusal;
use std::path::PathBuf;

pub struct PathCheck;

impl PathCheck {
    const DEVICE_NAMES: [&'static str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    const FORBIDDEN_CHARACTERS: [char; 3] = ['\\', ':', '\0'];
    const ROOT_CHARACTERS: [char; 2] = ['/', '\\'];
    const DRIVE_COLON: &'static str = ":";

    pub fn relative(text: &str) -> Result<PathBuf, FileRefusal> {
        Self::check_not_empty(text)?;
        Self::check_not_absolute(text)?;
        Self::check_characters(text)?;
        Self::check_parts(text)?;
        Ok(PathBuf::from(text))
    }

    fn check_not_empty(text: &str) -> Result<(), FileRefusal> {
        if text.is_empty() {
            return Err(FileRefusal::because("the path is empty"));
        }
        Ok(())
    }

    fn check_not_absolute(text: &str) -> Result<(), FileRefusal> {
        if text.starts_with(Self::ROOT_CHARACTERS) || Self::has_drive_prefix(text) {
            return Err(FileRefusal::because("the path is absolute"));
        }
        Ok(())
    }

    fn has_drive_prefix(text: &str) -> bool {
        text.get(1..2) == Some(Self::DRIVE_COLON)
    }

    fn check_characters(text: &str) -> Result<(), FileRefusal> {
        if text.contains(Self::FORBIDDEN_CHARACTERS) {
            return Err(FileRefusal::because(
                "the path has a backslash, a colon or a zero byte",
            ));
        }
        Ok(())
    }

    fn check_parts(text: &str) -> Result<(), FileRefusal> {
        for part in text.split('/') {
            Self::check_part(part)?;
        }
        Ok(())
    }

    fn check_part(part: &str) -> Result<(), FileRefusal> {
        Self::check_step(part)?;
        Self::check_ending(part)?;
        Self::check_device(part)
    }

    fn check_step(part: &str) -> Result<(), FileRefusal> {
        if part.is_empty() || part == "." || part == ".." {
            return Err(FileRefusal::because("the path has an empty, . or .. part"));
        }
        Ok(())
    }

    fn check_ending(part: &str) -> Result<(), FileRefusal> {
        if part.ends_with(['.', ' ']) {
            return Err(FileRefusal::because(
                "a path part ends with a dot or a space",
            ));
        }
        Ok(())
    }

    fn check_device(part: &str) -> Result<(), FileRefusal> {
        let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
        if Self::DEVICE_NAMES.contains(&stem.trim_end()) {
            return Err(FileRefusal::because("the path names a Windows device"));
        }
        Ok(())
    }
}
