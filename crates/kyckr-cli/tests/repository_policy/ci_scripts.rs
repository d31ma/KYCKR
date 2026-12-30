use std::fs;
use std::path::{Path, PathBuf};

pub struct CiScripts {
    files: Vec<(PathBuf, String)>,
}

impl CiScripts {
    pub fn read(paths: &[PathBuf]) -> Result<Self, std::io::Error> {
        let files = paths
            .iter()
            .map(|path| Ok((path.clone(), Self::text(path)?)))
            .collect::<Result<_, std::io::Error>>()?;
        Ok(Self { files })
    }

    pub fn without_a_user(&self, folder: &Path) -> Vec<&Path> {
        self.files
            .iter()
            .map(|(path, _)| path.as_path())
            .filter(|path| path.starts_with(folder))
            .filter(|script| !self.has_a_user(script))
            .collect()
    }

    fn has_a_user(&self, script: &Path) -> bool {
        let name = script
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.files
            .iter()
            .any(|(path, text)| path != script && text.contains(&name))
    }

    fn text(path: &Path) -> Result<String, std::io::Error> {
        Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
    }
}
