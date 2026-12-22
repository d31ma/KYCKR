use super::FileRefusal;
use std::path::PathBuf;

pub struct PathCheck;

impl PathCheck {
    const DEVICE_NAMES: [&'static str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    const FORBIDDEN_CHARACTERS: [char; 2] = ['\\', '\0'];
    const ROOT_CHARACTERS: [char; 2] = ['/', '\\'];
    const COLON: char = ':';
    const DRIVE_COLON: &'static str = ":";

    pub fn relative(text: &str) -> Result<PathBuf, FileRefusal> {
        Self::relative_on(text, cfg!(windows))
    }

    pub fn relative_on(text: &str, windows: bool) -> Result<PathBuf, FileRefusal> {
        Self::check_not_empty(text)?;
        Self::check_not_absolute(text)?;
        Self::check_windows_rules(text, windows)?;
        Self::check_characters(text)?;
        Self::check_control(text)?;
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
        if text.starts_with(Self::ROOT_CHARACTERS) {
            return Err(FileRefusal::because("the path is absolute"));
        }
        Ok(())
    }

    fn check_characters(text: &str) -> Result<(), FileRefusal> {
        if text.contains(Self::FORBIDDEN_CHARACTERS) {
            return Err(FileRefusal::because(
                "the path has a backslash or a zero byte",
            ));
        }
        Ok(())
    }

    fn check_control(text: &str) -> Result<(), FileRefusal> {
        if text.chars().any(char::is_control) {
            return Err(FileRefusal::because("the path has a control character"));
        }
        Ok(())
    }

    fn check_parts(text: &str) -> Result<(), FileRefusal> {
        for part in text.split('/') {
            Self::check_step(part)?;
        }
        Ok(())
    }

    fn check_step(part: &str) -> Result<(), FileRefusal> {
        if part.is_empty() || part == "." || part == ".." {
            return Err(FileRefusal::because("the path has an empty, . or .. part"));
        }
        Ok(())
    }

    fn check_windows_rules(text: &str, windows: bool) -> Result<(), FileRefusal> {
        if windows {
            return Self::windows_rules(text);
        }
        Ok(())
    }

    fn windows_rules(text: &str) -> Result<(), FileRefusal> {
        Self::check_drive(text)?;
        Self::check_colon(text)?;
        Self::check_windows_parts(text)
    }

    fn check_drive(text: &str) -> Result<(), FileRefusal> {
        if text.get(1..2) == Some(Self::DRIVE_COLON) {
            return Err(FileRefusal::because("the path is absolute"));
        }
        Ok(())
    }

    fn check_colon(text: &str) -> Result<(), FileRefusal> {
        if text.contains(Self::COLON) {
            return Err(FileRefusal::because("the path has a colon"));
        }
        Ok(())
    }

    fn check_windows_parts(text: &str) -> Result<(), FileRefusal> {
        for part in text.split('/') {
            Self::check_ending(part)?;
            Self::check_device(part)?;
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
