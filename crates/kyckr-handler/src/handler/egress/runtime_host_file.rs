use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) struct RuntimeHostFile;

impl RuntimeHostFile {
    const TEMPORARY_SUFFIX: &'static str = "tmp";
    #[cfg(unix)]
    const OWNER_ONLY: u32 = 0o600;

    pub(super) fn read(path: &Path) -> std::io::Result<Vec<(String, u16)>> {
        let text = Self::text_or_empty(std::fs::read(path))?;
        serde_json::from_slice(&text).map_err(std::io::Error::other)
    }

    pub(super) fn write(path: &Path, entries: &[(String, u16)]) -> std::io::Result<()> {
        let text = serde_json::to_vec(entries).map_err(std::io::Error::other)?;
        let temporary = Self::temporary(path);
        Self::create_folder(path)?;
        let _removed = std::fs::remove_file(&temporary);
        Self::write_new(&temporary, &text)?;
        std::fs::rename(&temporary, path)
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
