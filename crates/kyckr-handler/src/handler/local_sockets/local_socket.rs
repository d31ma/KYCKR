use super::{LocalSocketFailure, LocalSocketFile, LocalSocketPath};
use crate::Failure;
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalSocket {
    name: String,
    path: LocalSocketPath,
}

impl LocalSocket {
    const PATH: &'static str = "path";
    const LONGEST_NAME: usize = 32;
    const WRONG_NAME: &'static str = "needs a name of 1 to 32 lowercase letters and digits";
    const WRONG_MEMBERS: &'static str = "needs one member for each socket, path, with a text value";

    pub(super) fn parse(name: &str, entry: &Value) -> Result<Self, Failure> {
        Self::check_name(name)?;
        let path = Self::path_text(entry)
            .ok_or_else(|| LocalSocketFailure::declaration(Self::WRONG_MEMBERS))?;
        let path = LocalSocketPath::parse(path)?;
        LocalSocketFile::check(path.as_path())?;
        Ok(Self {
            name: name.to_owned(),
            path,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(in crate::handler) fn checked_path(&self) -> Result<&Path, Failure> {
        let path = self.path.as_path();
        LocalSocketFile::check(path)?;
        Ok(path)
    }

    fn check_name(name: &str) -> Result<(), Failure> {
        let length = (1..=Self::LONGEST_NAME).contains(&name.len());
        let characters = name.chars().all(Self::is_name_character);
        if [length, characters] != [true, true] {
            return Err(LocalSocketFailure::declaration(Self::WRONG_NAME));
        }
        Ok(())
    }

    fn is_name_character(character: char) -> bool {
        character.is_ascii_lowercase() || character.is_ascii_digit()
    }

    fn path_text(entry: &Value) -> Option<&str> {
        entry
            .as_object()
            .filter(|members| Self::has_one_member(members))
            .and_then(|members| members.get(Self::PATH))
            .and_then(Value::as_str)
    }

    fn has_one_member(members: &Map<String, Value>) -> bool {
        members.len() == 1
    }
}
