use crate::handler::HandlerSource;
use crate::handler::readiness::BackendLanguage;
use std::path::Path;

pub(super) struct WarmLanguages;

impl WarmLanguages {
    const ACCEPTED: [BackendLanguage; 15] = [
        BackendLanguage::JavaScript,
        BackendLanguage::TypeScript,
        BackendLanguage::Python,
        BackendLanguage::Ruby,
        BackendLanguage::Go,
        BackendLanguage::Lua,
        BackendLanguage::Cpp,
        BackendLanguage::Rust,
        BackendLanguage::Kotlin,
        BackendLanguage::Php,
        BackendLanguage::CSharp,
        BackendLanguage::FSharp,
        BackendLanguage::Dart,
        BackendLanguage::Java,
        BackendLanguage::Groovy,
    ];

    pub(super) fn accepts(source: &HandlerSource) -> bool {
        let language = BackendLanguage::from_path(Path::new(source.relative_path()));
        language.is_some_and(|language| Self::ACCEPTED.contains(&language))
    }
}
