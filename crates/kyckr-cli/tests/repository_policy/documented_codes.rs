use crate::repository_files::RepositoryFiles;
use std::path::{Path, PathBuf};

pub struct DocumentedCodes;

impl DocumentedCodes {
    const PREFIX: &'static str = "KY";
    const DIGITS: usize = 4;
    const CRATES: &'static str = "crates";
    const SOURCES: &'static str = "src";
    const SITE: &'static str = "website/content";
    const GUIDES: [&'static str; 9] = [
        "docs/APPLICATION_CONFIGURATION.md",
        "docs/APPLICATION_EVENTS.md",
        "docs/BACKEND_ANNOTATIONS.md",
        "docs/BEHAVIOR_ANNOTATIONS.md",
        "docs/BEHAVIOR_PROJECT_STRUCTURE.md",
        "docs/JOBS.md",
        "docs/MANAGED_STORAGE.md",
        "docs/RAW_AND_FILE_ANSWERS.md",
        "docs/SERVER_GUIDE.md",
    ];

    pub fn guides() -> Vec<String> {
        Self::GUIDES.map(String::from).to_vec()
    }

    pub fn site_files(root: &Path) -> Vec<String> {
        Self::files_under(&root.join(Self::SITE))
            .iter()
            .filter_map(|file| file.strip_prefix(root).ok())
            .map(|file| file.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    pub fn never_raised(root: &Path, documents: &[String]) -> Vec<String> {
        let sources = Self::source_text(root);
        let paths: Vec<PathBuf> = documents.iter().map(|name| root.join(name)).collect();
        let texts = RepositoryFiles::read_each(&paths, Self::read);
        documents
            .iter()
            .zip(&texts)
            .flat_map(|(document, text)| Self::unknown_in(document, text, &sources))
            .collect()
    }

    fn files_under(folder: &Path) -> Vec<PathBuf> {
        RepositoryFiles::under(folder, |_| true).unwrap_or_default()
    }

    fn unknown_in(guide: &str, text: &str, sources: &str) -> Vec<String> {
        text.split(Self::PREFIX)
            .skip(1)
            .filter_map(Self::number)
            .filter(|number| !sources.contains(number))
            .map(|number| format!("{guide}: {}{number}", Self::PREFIX))
            .collect()
    }

    fn number(rest: &str) -> Option<&str> {
        rest.get(..Self::DIGITS)
            .filter(|number| number.chars().all(|digit| digit.is_ascii_digit()))
    }

    fn source_text(root: &Path) -> String {
        let files: Vec<PathBuf> = Self::entries(&root.join(Self::CRATES))
            .iter()
            .flat_map(|package| Self::files_under(&package.join(Self::SOURCES)))
            .collect();
        RepositoryFiles::read_each(&files, Self::read).concat()
    }

    fn entries(folder: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
}
