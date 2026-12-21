use super::SettingFailure;
use serde_json::Value;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use yckr_core::failure::Failure;

pub struct LocalFolder {
    pub property: String,
    pub code: u16,
}

impl LocalFolder {
    pub fn read(&self, value: &Value) -> Result<PathBuf, Failure> {
        let path = self.absolute(self.text(value)?)?;
        let metadata = self.metadata(&path)?;
        self.not_link(&metadata)?;
        self.folder(&metadata)?;
        Ok(path)
    }

    pub fn read_later(&self, value: &Value) -> Result<PathBuf, Failure> {
        let path = self.absolute(self.text(value)?)?;
        std::fs::symlink_metadata(&path)
            .iter()
            .try_for_each(|metadata| self.present(metadata))?;
        Ok(path)
    }

    fn present(&self, metadata: &Metadata) -> Result<(), Failure> {
        self.not_link(metadata)?;
        self.folder(metadata)
    }

    fn text<'value>(&self, value: &'value Value) -> Result<&'value str, Failure> {
        value
            .as_str()
            .ok_or_else(|| self.invalid("must be the text of a folder path."))
    }

    fn absolute(&self, text: &str) -> Result<PathBuf, Failure> {
        let path = Path::new(text);
        if path.is_absolute() {
            return Ok(path.to_path_buf());
        }
        Err(self.invalid("must be an absolute path."))
    }

    fn metadata(&self, path: &Path) -> Result<Metadata, Failure> {
        std::fs::symlink_metadata(path).map_err(|_| self.invalid("must name a folder that exists."))
    }

    fn not_link(&self, metadata: &Metadata) -> Result<(), Failure> {
        if metadata.file_type().is_symlink() {
            return Err(self.invalid("must not be a link."));
        }
        Ok(())
    }

    fn folder(&self, metadata: &Metadata) -> Result<(), Failure> {
        if metadata.is_dir() {
            return Ok(());
        }
        Err(self.invalid("must be a folder, not a file."))
    }

    fn invalid(&self, rule: &str) -> Failure {
        SettingFailure::build(self.code, &self.property, rule)
    }
}
