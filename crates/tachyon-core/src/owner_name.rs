#[must_use]
pub fn owner_name(
    language: yckr_core::companion_language::CompanionLanguage,
    source: &str,
    source_path: &str,
) -> Option<String> {
    let wanted = yckr_core::declared_service::declared_service(source_path, source);
    if language == yckr_core::companion_language::CompanionLanguage::Rust {
        yckr_core::companion_syntax::block_named(source, "struct", wanted.as_deref())
            .map(|(name, _)| name)
    } else {
        yckr_core::companion_syntax::class_body_named(source, wanted.as_deref())
            .map(|(name, _)| name)
    }
}
