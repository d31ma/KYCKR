use super::test_unit_parameter_marks::TestUnitParameterMarks;
use crate::handler_declaration::{DeclaredHandler, lowercase_extension};
use crate::yon::built_in_error::BuiltInError;
use crate::yon::built_in_errors::BuiltInErrors;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use yckr_core::plan::{ErrorMethod, Plan};

pub(super) struct TestUnitBuiltInErrors;

impl TestUnitBuiltInErrors {
    const TEST_FOLDER: &'static str = "server/tests";
    const SERVER_FOLDER: &'static str = "server";
    const HANDLER_MARKS: [&'static str; 2] = ["HandlesError", "handles_error"];
    const PARAMETER_MARK: &'static str = "@param";
    const SIGNATURE_ENDS: [&'static str; 5] = ["{", "):", ") ->", ")\n", ")\r\n"];

    pub(super) fn lowered(declared: &DeclaredHandler) -> Option<String> {
        let declarations = Self::declarations(declared);
        declared.lowered().map(|lowered| {
            let marks = TestUnitParameterMarks::declarations(declared.relative_source(), lowered);
            format!("{lowered}{declarations}{marks}")
        })
    }

    fn declarations(declared: &DeclaredHandler) -> String {
        let relative_source = declared.relative_source();
        if !relative_source.starts_with(Self::TEST_FOLDER) {
            return String::new();
        }
        let extension = lowercase_extension(relative_source);
        Self::project_declarations(declared.project_root(), &extension)
    }

    fn project_declarations(root: &Path, extension: &str) -> String {
        let mut files = Vec::new();
        Self::collect_files(root, &root.join(Self::SERVER_FOLDER), &mut files);
        files.retain(|relative| Self::has_extension(relative, extension));
        let own_types = Self::type_names(&files);
        files
            .iter()
            .map(|relative| Self::file_declarations(root, relative, extension, &own_types))
            .find(Self::is_present)
            .map(Self::on_new_line)
            .unwrap_or_default()
    }

    fn type_names(files: &[PathBuf]) -> BTreeSet<String> {
        files
            .iter()
            .filter_map(|relative| relative.file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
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

    fn file_declarations(
        root: &Path,
        relative: &Path,
        extension: &str,
        own_types: &BTreeSet<String>,
    ) -> &'static str {
        let contents = std::fs::read_to_string(root.join(relative)).unwrap_or_default();
        let plan = Self::plan_naming(Self::handled_built_in(&contents, own_types));
        BuiltInErrors::source(extension, &plan)
    }

    fn handled_built_in(contents: &str, own_types: &BTreeSet<String>) -> Option<BuiltInError> {
        let mut signatures = Self::handler_signatures(contents);
        if signatures.is_empty() {
            return None;
        }
        signatures.extend(Self::parameter_lines(contents));
        Self::first_built_in(&signatures.join("\n"), &BTreeSet::new())
            .or_else(|| Self::first_built_in(contents, own_types))
    }

    fn handler_signatures(contents: &str) -> Vec<&str> {
        Self::HANDLER_MARKS
            .into_iter()
            .flat_map(|mark| contents.split(mark).skip(1))
            .map(Self::signature)
            .collect()
    }

    fn signature(after_mark: &str) -> &str {
        let end = Self::SIGNATURE_ENDS
            .into_iter()
            .filter_map(|end| after_mark.find(end))
            .min()
            .unwrap_or(after_mark.len());
        &after_mark[..end]
    }

    fn parameter_lines(contents: &str) -> Vec<&str> {
        contents
            .lines()
            .filter(|line| line.contains(Self::PARAMETER_MARK))
            .collect()
    }

    fn first_built_in(text: &str, own_types: &BTreeSet<String>) -> Option<BuiltInError> {
        text.split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !own_types.contains(*word))
            .find_map(BuiltInError::named)
    }

    fn plan_naming(error_type: Option<BuiltInError>) -> Plan {
        Plan {
            providers: Vec::new(),
            controller: String::new(),
            routes: Vec::new(),
            errors: error_type.map(Self::error_method).into_iter().collect(),
        }
    }

    fn error_method(error_type: BuiltInError) -> ErrorMethod {
        ErrorMethod {
            owner: String::new(),
            method: String::new(),
            error_type: error_type.name().to_owned(),
            takes_request: false,
            status: 0,
            returns: String::new(),
            documentation: String::new(),
        }
    }

    fn on_new_line(declarations: &str) -> String {
        format!("\n{declarations}")
    }

    fn is_present(declarations: &&'static str) -> bool {
        !declarations.is_empty()
    }
}

#[cfg(test)]
mod tests;
