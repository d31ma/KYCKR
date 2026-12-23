use std::fs;
use std::path::{Path, PathBuf};

pub struct HelperFileNames;

impl HelperFileNames {
    const FOLDERS: [&'static str; 2] = [
        "crates/kyckr-handler/src/handler/adapters",
        "crates/kyckr-handler/src/handler/preludes",
    ];
    const RETIRED_PARTS: [&'static str; 2] = ["tach", "yon"];

    pub fn files(root: &Path) -> Vec<PathBuf> {
        Self::FOLDERS
            .into_iter()
            .flat_map(|folder| Self::entries(&root.join(folder)))
            .collect()
    }

    pub fn with_retired_word(root: &Path) -> Vec<PathBuf> {
        let mut files = Self::files(root);
        files.retain(|path| Self::holds_retired_word(path));
        files
    }

    fn holds_retired_word(path: &Path) -> bool {
        fs::read_to_string(path)
            .expect("helper file text")
            .to_lowercase()
            .contains(&Self::RETIRED_PARTS.concat())
    }

    fn entries(folder: &Path) -> Vec<PathBuf> {
        fs::read_dir(folder)
            .expect("helper folder")
            .map(|entry| entry.expect("helper file").path())
            .collect()
    }
}
