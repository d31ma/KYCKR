use super::{Failure, GoReservedNames};
use crate::KyckrCode;
use crate::annotation_modules::staged_files::StagedFiles;
use crate::model_sources::ModelSources;
use std::path::{Path, PathBuf};
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::go_source::{self, GoFile};
use yckr_core::source_mask;

pub(super) struct GoPreludeNames;

impl GoPreludeNames {
    const CODE: u16 = 1380;
    const SHARED_FOLDER: &'static str = "server/shared";

    pub(super) fn check(
        source_root: &Path,
        entry: &Path,
        program: &[u8],
        models: &ModelSources,
    ) -> Result<(), Failure> {
        let mut files = vec![entry.to_path_buf()];
        files.extend(Self::role_files(&String::from_utf8_lossy(program)));
        files.extend(models.project_files().into_iter().map(|(path, _)| path));
        files.extend(Self::shared_files(source_root));
        Self::check_files(source_root, &files)
    }

    fn role_files(program: &str) -> Vec<PathBuf> {
        GoFile::split(program)
            .into_iter()
            .filter(|file| !file.path.is_empty())
            .map(|file| PathBuf::from(file.path))
            .collect()
    }

    fn shared_files(source_root: &Path) -> Vec<PathBuf> {
        let mut files = StagedFiles::beneath(source_root, Path::new(Self::SHARED_FOLDER));
        files.retain(|relative| {
            relative
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("go"))
        });
        files
    }

    fn check_files(source_root: &Path, files: &[PathBuf]) -> Result<(), Failure> {
        for relative in files {
            Self::check_file(source_root, relative)?;
        }
        Ok(())
    }

    fn check_file(source_root: &Path, relative: &Path) -> Result<(), Failure> {
        let portable = relative.to_string_lossy().replace('\\', "/");
        let source = std::fs::read_to_string(source_root.join(relative))
            .map_err(|error| Self::unreadable(&portable, &error))?;
        let code = source_mask::masked_source(relative, &source)?;
        for declared in go_source::types(&code) {
            Self::check_name(&portable, &declared.name)?;
        }
        Ok(())
    }

    fn check_name(file: &str, name: &str) -> Result<(), Failure> {
        GoReservedNames::reserved_as(name)
            .map_or(Ok(()), |reserved| Err(Self::taken(file, name, &reserved)))
    }

    fn unreadable(file: &str, error: &std::io::Error) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2001),
            format!("Cannot read '{file}': {error}"),
            None,
            source_span(file, 0, 0),
        ))
    }

    fn taken(file: &str, name: &str, reserved: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The Go type name '{name}' in '{file}' is reserved: KYCKR keeps {reserved} for its own Go code."
            ),
            Some(format!(
                "KYCKR adds its own Go code to the Go handlers and tests, and Go allows each name only once. Give '{name}' in '{file}' another name."
            )),
            source_span(file, 0, 0),
        ))
    }
}

#[cfg(test)]
mod tests;
