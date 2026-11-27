mod behavior_body;
mod fsharp_answer;
mod fsharp_behaviors;
mod fsharp_constructor_props;
mod fsharp_events;
mod fsharp_helper_ownership;
mod fsharp_mapping_models;
mod fsharp_markers;
mod fsharp_project;
mod fsharp_spans;
mod fsharp_style;
#[cfg(test)]
mod fsharp_tac_helper_tests;
mod fsharp_tac_helpers;
mod fsharp_test_construction;
mod fsharp_test_unit;
mod fsharp_view;
mod fsharp_yon;
mod later_features;
mod mapping_record;
mod mapping_shape;

use dyckr::fsharp_attribute_line::AttributeLine;
use behavior_body::BehaviorBody;
use dyckr::fsharp_block_kind::BlockKind;
use dyckr::fsharp_field_need::FieldNeed;
pub(crate) use dyckr::fsharp_field_needs::FieldNeeds;
pub(crate) use fsharp_answer::FsharpAnswer;
pub(crate) use fsharp_behaviors::FsharpBehaviors;
use dyckr::fsharp_body::FsharpBody;
pub(crate) use fsharp_constructor_props::FsharpConstructorProps;
use fsharp_events::FsharpEvents;
use fsharp_helper_ownership::FsharpHelperOwnership;
pub(crate) use dyckr::fsharp_lexer::FsharpLexer;
pub(crate) use dyckr::fsharp_lines::FsharpLines;
pub(crate) use fsharp_mapping_models::FsharpMappingModels;
pub(crate) use fsharp_markers::FsharpMarkers;
use dyckr::fsharp_parameters::FsharpParameters;
pub(crate) use fsharp_project::FsharpProject;
pub(crate) use dyckr::fsharp_shadow::FsharpShadow;
pub(crate) use fsharp_spans::FsharpSpans;
pub(crate) use fsharp_style::FsharpStyle;
pub(crate) use fsharp_tac_helpers::FsharpTacHelpers;
use fsharp_test_construction::FsharpTestConstruction;
pub(crate) use fsharp_test_unit::FsharpTestUnit;
use dyckr::fsharp_type::FsharpType;
use dyckr::fsharp_value::FsharpValue;
pub(crate) use fsharp_view::FsharpView;
pub(crate) use fsharp_yon::FsharpYon;
use later_features::LaterFeatures;
use dyckr::fsharp_line_kind::LineKind;
use dyckr::fsharp_member_header::MemberHeader;
pub(crate) use dyckr::fsharp_member_line::MemberLine;
use dyckr::fsharp_member_words::MemberWords;
use dyckr::fsharp_open_block::OpenBlock;
use dyckr::fsharp_record_fields::RecordFields;
use dyckr::fsharp_shadow_writer::ShadowWriter;
use dyckr::fsharp_source_line::SourceLine;
use dyckr::fsharp_type_form::TypeForm;
use dyckr::fsharp_type_header::TypeHeader;
use dyckr::fsharp_type_name::TypeName;

use std::path::{Path, PathBuf};

pub(crate) struct FsharpSource;

impl FsharpSource {
    pub(crate) const EXTENSION: &'static str = "fs";
    const SYNTAX: [(&'static str, &'static str); 1] = [(dyckr::fsharp_syntax::EXTENSION, "cs")];
    const GENERATED_PART: &'static str = "\n//__YON_CSHARP__\n";
    const WEB_PART: &'static str = "\n//__TAC_FSHARP__\n";
    const RUNTIME_PART: &'static str = "\n//__FSHARP_BEHAVIOR_RUNTIME__\n";
    const MODELS_NAMESPACE: &'static str = "namespace rec Models\n";

    pub(crate) fn is_fsharp(source: &Path) -> bool {
        source
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(dyckr::fsharp_syntax::EXTENSION))
    }


    pub(crate) fn syntax(extension: &str) -> &str {
        Self::SYNTAX
            .iter()
            .find(|(language, _)| *language == extension)
            .map_or(extension, |(_, syntax)| syntax)
    }

    pub(crate) fn refuse_unsupported(
        view: &FsharpView,
        source: &Path,
        contents: &str,
    ) -> Result<(), crate::Failure> {
        FieldNeeds::refuse(source, contents)?;
        LaterFeatures::refuse(view, source, contents)
    }

    pub(crate) fn with_generated(fsharp: &str, csharp: &str) -> String {
        format!("{fsharp}{}{csharp}", Self::GENERATED_PART)
    }

    pub(crate) fn web_body(csharp: &str, fsharp: &str) -> String {
        let joined = (!fsharp.is_empty()).then(|| format!("{csharp}{}{fsharp}", Self::WEB_PART));
        joined.unwrap_or_else(|| csharp.to_owned())
    }

    pub(crate) fn web_split(text: &str) -> (&str, &str) {
        text.split_once(Self::WEB_PART).unwrap_or((text, ""))
    }

    pub(crate) fn web_namespace(namespace: &str, fsharp: &str) -> String {
        let written =
            (!fsharp.is_empty()).then(|| format!("namespace rec {namespace}\n{fsharp}\n"));
        written.unwrap_or_default()
    }

    pub(crate) fn models_file(models: &[(PathBuf, String)]) -> String {
        Self::models_text(models)
    }

    fn models_text(models: &[(PathBuf, String)]) -> String {
        let mut file = String::from(Self::MODELS_NAMESPACE);
        for (path, source) in models {
            file.push_str(&FsharpLines::located(path, source));
            file.push('\n');
        }
        file
    }

    pub(crate) fn with_runtime(csharp: &str, runtime: &str) -> String {
        let joined =
            (!runtime.is_empty()).then(|| format!("{csharp}{}{runtime}", Self::RUNTIME_PART));
        joined.unwrap_or_else(|| csharp.to_owned())
    }

    pub(crate) fn runtime_namespace(namespace: &str, runtime: &str) -> String {
        let written =
            (!runtime.is_empty()).then(|| format!("namespace {namespace} {{\n{runtime}\n}}\n"));
        written.unwrap_or_default()
    }

    pub(crate) fn runtime_split(csharp: &str) -> (&str, &str) {
        csharp
            .split_once(Self::RUNTIME_PART)
            .unwrap_or((csharp, ""))
    }

    pub(crate) fn split(program: &str) -> (&str, &str) {
        program
            .split_once(Self::GENERATED_PART)
            .unwrap_or((program, ""))
    }
}

#[cfg(test)]
mod tests {
    use super::FsharpSource;
    use std::path::Path;

    #[test]
    fn the_generated_csharp_follows_the_authored_fsharp() {
        let program =
            FsharpSource::with_generated("type A() = class end", "sealed class Handler {}");
        assert_eq!(
            FsharpSource::split(&program),
            ("type A() = class end", "sealed class Handler {}")
        );
        assert_eq!(FsharpSource::split("type A() = class end").1, "");
    }

    #[test]
    fn csharp_reads_the_fsharp_models_of_its_realm_too() {
        assert_eq!(dyckr::dotnet_model_languages::dotnet_model_languages("cs"), ["cs", "fs"]);
        assert_eq!(dyckr::dotnet_model_languages::dotnet_model_languages("kt"), ["kt"]);
    }

    #[test]
    fn only_fs_files_are_fsharp() {
        assert!(FsharpSource::is_fsharp(Path::new(
            "server/controllers/A.fs"
        )));
        assert!(!FsharpSource::is_fsharp(Path::new(
            "server/controllers/A.cs"
        )));
    }
}
