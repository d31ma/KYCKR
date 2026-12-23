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

    pub fn never_raised(root: &Path) -> Vec<String> {
        let sources = Self::source_text(root);
        Self::GUIDES
            .into_iter()
            .flat_map(|guide| Self::unknown_in(root, guide, &sources))
            .collect()
    }

    pub fn never_raised_in_the_site(root: &Path) -> Vec<String> {
        let sources = Self::source_text(root);
        Self::site_files(root)
            .iter()
            .flat_map(|file| Self::unknown_in(root, file, &sources))
            .collect()
    }

    pub fn site_files(root: &Path) -> Vec<String> {
        Self::files_under(&root.join(Self::SITE))
            .iter()
            .filter_map(|file| file.strip_prefix(root).ok())
            .map(|file| file.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    fn files_under(path: &Path) -> Vec<PathBuf> {
        if !path.is_dir() {
            return vec![path.to_path_buf()];
        }
        Self::entries(path)
            .iter()
            .flat_map(|entry| Self::files_under(entry))
            .collect()
    }

    fn unknown_in(root: &Path, guide: &str, sources: &str) -> Vec<String> {
        let text = Self::read(&root.join(guide));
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
        Self::entries(&root.join(Self::CRATES))
            .iter()
            .map(|package| Self::folder_text(&package.join(Self::SOURCES)))
            .collect()
    }

    fn folder_text(folder: &Path) -> String {
        Self::entries(folder)
            .iter()
            .map(|path| Self::path_text(path))
            .collect()
    }

    fn path_text(path: &Path) -> String {
        if path.is_dir() {
            return Self::folder_text(path);
        }
        Self::read(path)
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
