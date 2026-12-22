use super::RuntimeHostEntry;
use serde_json::Value;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) struct RuntimeHostFile;

impl RuntimeHostFile {
    const TEMPORARY_SUFFIX: &'static str = "tmp";
    #[cfg(unix)]
    const OWNER_ONLY: u32 = 0o600;

    pub(super) fn read(path: &Path) -> std::io::Result<Vec<RuntimeHostEntry>> {
        let text = Self::text_or_empty(std::fs::read(path))?;
        let rows = serde_json::from_slice::<Vec<(String, u16, bool)>>(&text)
            .or_else(|_| Self::short_rows(&text))
            .map_err(std::io::Error::other)?;
        Ok(rows.into_iter().map(Self::entry).collect())
    }

    pub(super) fn write(path: &Path, entries: &[RuntimeHostEntry]) -> std::io::Result<()> {
        let rows = entries
            .iter()
            .map(RuntimeHostEntry::to_value)
            .collect::<Vec<_>>();
        let text = serde_json::to_vec(&Value::Array(rows)).map_err(std::io::Error::other)?;
        let temporary = Self::temporary(path);
        Self::create_folder(path)?;
        let _removed = std::fs::remove_file(&temporary);
        Self::write_new(&temporary, &text)?;
        std::fs::rename(&temporary, path)
    }

    fn short_rows(text: &[u8]) -> serde_json::Result<Vec<(String, u16, bool)>> {
        let rows = serde_json::from_slice::<Vec<(String, u16)>>(text)?;
        Ok(rows
            .into_iter()
            .map(|(host, port)| (host, port, false))
            .collect())
    }

    fn entry((host, port, local): (String, u16, bool)) -> RuntimeHostEntry {
        RuntimeHostEntry::with_mark(&host, port, local)
    }

    fn text_or_empty(read: std::io::Result<Vec<u8>>) -> std::io::Result<Vec<u8>> {
        match read {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(b"[]".to_vec()),
            other => other,
        }
    }

    fn temporary(path: &Path) -> PathBuf {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(
            ".{}.{}",
            std::process::id(),
            Self::TEMPORARY_SUFFIX
        ));
        path.with_file_name(name)
    }

    fn create_folder(path: &Path) -> std::io::Result<()> {
        let folder = path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(folder)
    }

    fn write_new(path: &Path, text: &[u8]) -> std::io::Result<()> {
        let mut file = Self::options().open(path)?;
        file.write_all(text)?;
        file.sync_all()
    }

    #[cfg(unix)]
    fn options() -> std::fs::OpenOptions {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true).mode(Self::OWNER_ONLY);
        options
    }

    #[cfg(not(unix))]
    fn options() -> std::fs::OpenOptions {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        options
    }
}
