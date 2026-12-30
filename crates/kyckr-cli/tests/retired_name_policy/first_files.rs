use super::guide_names::GuideNames;
use super::retired_words::RetiredWords;
use std::fs;
use std::path::{Path, PathBuf};

pub struct FirstFiles;

impl FirstFiles {
    const OTHER_FOLDERS: [&'static str; 2] = ["docs", "website/vendor"];
    const TEXT_ENDING: &'static str = "md";
    const MANIFESTS: [&'static str; 2] = ["Cargo.toml", "package.json"];
    const DESCRIPTION: &'static str = "description";

    pub fn of(root: &Path, files: Vec<PathBuf>) -> Vec<PathBuf> {
        let other_folders = Self::OTHER_FOLDERS.map(|folder| root.join(folder));
        files
            .into_iter()
            .filter(|path| !other_folders.iter().any(|folder| path.starts_with(folder)))
            .filter(|path| Self::is_text(path) || Self::is_manifest(path))
            .collect()
    }

    pub fn retired_names(path: &Path) -> Result<Vec<String>, std::io::Error> {
        let text = fs::read_to_string(path)?;
        Ok(if Self::is_manifest(path) {
            RetiredWords::identifiers(&Self::description(&text))
        } else {
            GuideNames::in_prose(&text)
        })
    }

    fn is_text(path: &Path) -> bool {
        path.extension()
            .is_some_and(|ending| ending == Self::TEXT_ENDING)
    }

    fn is_manifest(path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| Self::MANIFESTS.contains(&name))
    }

    pub fn description(manifest: &str) -> String {
        manifest
            .lines()
            .filter(|line| {
                line.trim_start_matches([' ', '"'])
                    .starts_with(Self::DESCRIPTION)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
