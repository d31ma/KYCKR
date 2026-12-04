#[must_use]
pub fn with_required_constructor(
    language: yckr_core::companion_language::CompanionLanguage,
    source: &str,
    source_path: &str,
    _needs_all: bool,
    constructed: &[(String, String)],
) -> String {
    let source = yckr_core::without_bom::without_bom(source);
    let wanted = yckr_core::declared_service::declared_service(source_path, source);
    let Some((_name, body)) =
        yckr_core::companion_syntax::class_body_named(source, wanted.as_deref())
    else {
        return source.to_owned();
    };
    let fields = constructed;
    if fields.is_empty() {
        return source.to_owned();
    }
    let constructor = match language {
        yckr_core::companion_language::CompanionLanguage::Swift => {
            yckr_core::companion_converters::swift_constructor(fields)
        }
        yckr_core::companion_language::CompanionLanguage::Kotlin => {
            yckr_core::companion_converters::kotlin_constructor(fields)
        }
        yckr_core::companion_language::CompanionLanguage::CSharp
        | yckr_core::companion_language::CompanionLanguage::CSharpBrowser
        | yckr_core::companion_language::CompanionLanguage::Rust => {
            return source.to_owned();
        }
    };
    let body_end = body.as_ptr() as usize - source.as_ptr() as usize + body.len();
    format!(
        "{}{constructor}{}",
        &source[..body_end],
        &source[body_end..]
    )
}
