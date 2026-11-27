use std::path::Path;

#[cfg(test)]
mod tests;

pub(crate) struct ClassFileName;

impl ClassFileName {
    pub(crate) fn matches(path: &Path, name: &str) -> bool {
        yckr_core::class_file_name::class_file_matches(path, name)
    }

    pub(crate) fn preferred(path: &Path, name: &str) -> String {
        yckr_core::class_file_name::preferred_class_file(path, name)
    }

    pub(crate) fn declared(path: &Path, source: &str) -> Option<String> {
        Self::read_name(path, source)
    }

    pub(crate) fn matching_declaration(path: &Path, source: &str) -> Option<String> {
        Self::find_declaration(path, source)
    }

    fn find_declaration(path: &Path, source: &str) -> Option<String> {
        super::declaration_names(path, source)
            .ok()?
            .into_iter()
            .find(|name| Self::matches(path, name))
    }

    fn read_name(path: &Path, source: &str) -> Option<String> {
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("rs") => super::single_class::Parser::declared_name(path, source)
                .ok()
                .flatten()
                .or_else(|| {
                    super::declaration_names(path, source)
                        .ok()?
                        .into_iter()
                        .next()
                }),
            _ => path.file_stem()?.to_str().map(str::to_owned),
        }
    }
}
