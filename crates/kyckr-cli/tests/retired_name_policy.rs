use std::fs;
use std::path::{Path, PathBuf};

struct RetiredNamePolicy;

impl RetiredNamePolicy {
    const RETIRED_PARTS: [[&'static str; 2]; 4] = [
        ["tach", "yon::"],
        ["namespace tach", "yon"],
        ["_cpp/tach", "yon"],
        ["<tach", "yon/"],
    ];
    const SKIPPED_FOLDERS: [&'static str; 5] =
        ["target", "node_modules", "dist", "graphify-out", "adr"];
    const HISTORY_FILE: &'static str = "CHANGELOG.md";

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn retired_names() -> Vec<String> {
        Self::RETIRED_PARTS
            .iter()
            .map(|parts| parts.concat())
            .collect()
    }

    fn holds_retired_name(text: &str, retired: &[String]) -> bool {
        let lower_text = text.to_lowercase();
        retired
            .iter()
            .any(|name| lower_text.contains(name.as_str()))
    }

    fn is_skipped(path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        name.starts_with('.') || name == Self::HISTORY_FILE || Self::SKIPPED_FOLDERS.contains(&name)
    }

    fn files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(path) = pending.pop() {
            if path.is_dir() {
                pending.extend(Self::entries(&path)?);
            } else {
                found.push(path);
            }
        }
        found.sort();
        Ok(found)
    }

    fn entries(folder: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder)? {
            entries.push(entry?.path());
        }
        entries.retain(|path| !Self::is_skipped(path));
        Ok(entries)
    }

    fn file_holds_retired_name(path: &Path, retired: &[String]) -> bool {
        let content = fs::read(path).unwrap_or_default();
        Self::holds_retired_name(&String::from_utf8_lossy(&content), retired)
    }

    fn offending_files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let retired = Self::retired_names();
        let mut files = Self::files(root)?;
        files.retain(|path| Self::file_holds_retired_name(path, &retired));
        Ok(files)
    }
}

#[test]
fn the_retired_cpp_namespace_does_not_come_back() -> Result<(), std::io::Error> {
    let offending = RetiredNamePolicy::offending_files(&RetiredNamePolicy::repository_root())?;
    assert!(
        offending.is_empty(),
        "retired C++ namespace found in: {offending:?}"
    );
    Ok(())
}

#[test]
fn the_check_finds_the_retired_namespace_and_accepts_the_new_one() {
    let retired = RetiredNamePolicy::retired_names();
    let old_name = ["tach", "yon::json::JsonNode"].concat();
    assert!(RetiredNamePolicy::holds_retired_name(&old_name, &retired));
    assert!(!RetiredNamePolicy::holds_retired_name(
        "yckr::json::JsonNode",
        &retired
    ));
}
