use super::{Failure, GoHandler};
use crate::KyckrCode;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::go_source::{GoFile, GoType};

pub(super) struct GoPreludeNames {
    reserved: BTreeSet<String>,
}

impl GoPreludeNames {
    const CODE: u16 = 1380;
    const PRELUDE_PATH: &'static str = "prelude.go";
    const VALUE_NAMES: [&'static str; 3] = ["Relay", "YonGateway", "YonLog"];

    pub(super) fn check(
        program: &[u8],
        mut project_files: Vec<(PathBuf, String)>,
    ) -> Result<(), Failure> {
        project_files.extend(Self::role_files(&String::from_utf8_lossy(program)));
        Self::of_prelude()?.check_files(&project_files)
    }

    fn of_prelude() -> Result<Self, Failure> {
        let types = Self::types(Path::new(Self::PRELUDE_PATH), GoHandler::PRELUDE)?;
        let mut reserved = BTreeSet::from(Self::VALUE_NAMES.map(String::from));
        reserved.extend(types.into_iter().map(|declared| declared.name));
        Ok(Self { reserved })
    }

    fn role_files(program: &str) -> Vec<(PathBuf, String)> {
        GoFile::split(program)
            .into_iter()
            .filter(|file| !file.path.is_empty())
            .map(|file| (PathBuf::from(file.path), file.text))
            .collect()
    }

    fn types(path: &Path, source: &str) -> Result<Vec<GoType>, Failure> {
        let code = yckr_core::source_mask::masked_source(path, source)?;
        Ok(yckr_core::go_source::types(&code))
    }

    fn check_files(&self, files: &[(PathBuf, String)]) -> Result<(), Failure> {
        for (path, source) in files {
            self.check_types(path, &Self::types(path, source)?)?;
        }
        Ok(())
    }

    fn check_types(&self, path: &Path, types: &[GoType]) -> Result<(), Failure> {
        types
            .iter()
            .find(|declared| self.reserved.contains(&declared.name))
            .map_or(Ok(()), |declared| Err(Self::failure(path, &declared.name)))
    }

    fn failure(path: &Path, name: &str) -> Failure {
        let file = path.to_string_lossy();
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The Go type '{name}' in '{file}' has the same name as KYCKR's own Go '{name}'."
            ),
            Some(format!(
                "KYCKR adds its own Go names to every Go handler, and Go allows each name only once. Give the type '{name}' in '{file}' another name."
            )),
            source_span(&file, 0, 0),
        ))
    }
}
