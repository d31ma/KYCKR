use crate::handler_declaration::{DeclaredHandler, lowercase_extension};
use crate::yon::built_in_errors::BuiltInErrors;
use crate::yon::parser;
use std::path::{Path, PathBuf};

pub(super) struct TestUnitBuiltInErrors;

impl TestUnitBuiltInErrors {
    const TEST_FOLDER: &'static str = "server/tests";
    const SERVER_FOLDER: &'static str = "server";

    pub(super) fn lowered(declared: &DeclaredHandler) -> Option<String> {
        let declarations = Self::declarations(declared);
        declared
            .lowered()
            .map(|lowered| format!("{lowered}{declarations}"))
    }

    fn declarations(declared: &DeclaredHandler) -> String {
        let relative_source = declared.relative_source();
        if !relative_source.starts_with(Self::TEST_FOLDER) {
            return String::new();
        }
        let extension = lowercase_extension(relative_source);
        Self::project_declarations(declared.source_root().path(), &extension)
    }

    fn project_declarations(root: &Path, extension: &str) -> String {
        let mut files = Vec::new();
        Self::collect_files(root, &root.join(Self::SERVER_FOLDER), &mut files);
        files
            .iter()
            .filter(|relative| Self::has_extension(relative, extension))
            .map(|relative| Self::file_declarations(root, relative, extension))
            .find(Self::is_present)
            .map(Self::on_new_line)
            .unwrap_or_default()
    }

    fn collect_files(root: &Path, folder: &Path, files: &mut Vec<PathBuf>) {
        for path in Self::entries(folder) {
            Self::visit(root, &path, files);
        }
    }

    fn visit(root: &Path, path: &Path, files: &mut Vec<PathBuf>) {
        if path.is_dir() {
            Self::collect_files(root, path, files);
            return;
        }
        files.extend(path.strip_prefix(root).ok().map(Path::to_path_buf));
    }

    fn entries(folder: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    }

    fn has_extension(relative: &Path, extension: &str) -> bool {
        lowercase_extension(relative) == extension
    }

    fn file_declarations(root: &Path, relative: &Path, extension: &str) -> &'static str {
        let contents = std::fs::read_to_string(root.join(relative)).unwrap_or_default();
        let parsed = parser::parse(relative, &contents).ok().flatten();
        parsed.map_or("", |parsed| {
            BuiltInErrors::source(extension, &parsed.plan)
        })
    }

    fn on_new_line(declarations: &str) -> String {
        format!("\n{declarations}")
    }

    fn is_present(declarations: &&'static str) -> bool {
        !declarations.is_empty()
    }
}
