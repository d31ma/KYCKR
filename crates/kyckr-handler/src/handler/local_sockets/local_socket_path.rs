use super::LocalSocketFailure;
use crate::Failure;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LocalSocketPath {
    path: PathBuf,
}

impl LocalSocketPath {
    const ROOT: char = '/';
    const MOST_BYTES: usize = 103;
    const STEPS: [&'static str; 3] = ["", ".", ".."];
    const RULE: &'static str = "needs an absolute path of at most 103 bytes, with no empty, '.' or '..' part and no control character";

    pub(super) fn parse(text: &str) -> Result<Self, Failure> {
        let checks = [
            text.len() <= Self::MOST_BYTES,
            !text.chars().any(char::is_control),
            Self::has_plain_parts(text),
        ];
        if checks != [true; 3] {
            return Err(LocalSocketFailure::declaration(Self::RULE));
        }
        Ok(Self {
            path: PathBuf::from(text),
        })
    }

    pub(super) fn as_path(&self) -> &Path {
        &self.path
    }

    fn has_plain_parts(text: &str) -> bool {
        text.strip_prefix(Self::ROOT)
            .is_some_and(|rest| rest.split(Self::ROOT).all(Self::is_plain))
    }

    fn is_plain(part: &str) -> bool {
        !Self::STEPS.contains(&part)
    }
}
