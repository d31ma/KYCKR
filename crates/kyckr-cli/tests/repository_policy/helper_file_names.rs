use std::fs;
use std::path::{Path, PathBuf};

pub struct HelperFileNames;

impl HelperFileNames {
    const FOLDERS: [&'static str; 2] = [
        "crates/kyckr-handler/src/handler/adapters",
        "crates/kyckr-handler/src/handler/preludes",
    ];
    const RETIRED_PARTS: [&'static str; 2] = ["tach", "yon"];

    pub fn files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Vec::new();
        for folder in Self::FOLDERS {
            files.extend(Self::entries(&root.join(folder))?);
        }
        Ok(files)
    }

    pub fn with_retired_word(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Self::files(root)?;
        files.retain(|path| Self::holds_retired_word(path));
        Ok(files)
    }

    fn holds_retired_word(path: &Path) -> bool {
        let content = fs::read(path).unwrap_or_default();
        String::from_utf8_lossy(&content)
            .to_lowercase()
            .contains(&Self::RETIRED_PARTS.concat())
    }

    fn entries(folder: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder)? {
            entries.push(entry?.path());
        }
        Ok(entries)
    }
}
