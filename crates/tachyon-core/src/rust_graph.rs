use yckr_core::companion_failures::unnamed_service;
use yckr_core::companion_member::rust_struct_fields;
use yckr_core::companion_syntax::{block_named, blocks};
use yckr_core::declared_service::declared_service;
use yckr_core::failure::Failure;
use yckr_core::rust_construction::RustConstruction;
use yckr_core::rust_held_fields::RustHeldFields;
use yckr_core::rust_owner_table::rust_owner_table;
use yckr_core::unicode_name::UnicodeName;

pub struct RustGraph;

impl RustGraph {
    #[must_use]
    pub fn declares_module(source: &str, name: &str) -> bool {
        blocks(source, "mod")
            .iter()
            .any(|(header, _)| UnicodeName::leading(header.trim()) == name)
    }

    #[must_use]
    pub fn type_names(source: &str) -> std::collections::BTreeSet<String> {
        ["struct", "trait", "enum"]
            .iter()
            .flat_map(|keyword| blocks(source, keyword))
            .map(|(header, _)| UnicodeName::leading(header.trim()))
            .collect()
    }

    pub fn instance(
        source: &str,
        path: &str,
        name: &str,
        services: &std::collections::BTreeSet<String>,
    ) -> Result<(String, std::collections::BTreeSet<String>), Failure> {
        RustConstruction::graph_instance(source, path, name, services)
    }

    pub fn constructor_inputs(
        source: &str,
        path: &str,
        name: &str,
    ) -> Result<Vec<String>, Failure> {
        RustConstruction::constructor_inputs(source, path, name)
    }

    pub fn dependencies(
        source: &str,
        path: &str,
        name: &str,
    ) -> Result<std::collections::BTreeSet<String>, Failure> {
        RustConstruction::arc_dependencies(source, path, name)
    }

    pub fn table(
        source: &str,
        path: &str,
        instance: &str,
        events: (&[String], &str),
    ) -> Result<String, Failure> {
        let table = rust_owner_table(source, path, events.0, events.1, false)?;
        let name =
            declared_service(path, source).ok_or_else(|| unnamed_service(path, None, "struct"))?;
        let (_, members) = table
            .split_once("\nvec![")
            .ok_or_else(|| unnamed_service(path, Some(&name), "struct"))?;
        let members = members
            .strip_suffix("]\n}\n")
            .ok_or_else(|| unnamed_service(path, Some(&name), "struct"))?;
        Ok(format!(
            "pub fn tac_members_{name}(scope: &NativeServiceScope) -> ::core::result::Result<Vec<(&'static str, TacMember)>, String> {{\nlet instance = {instance};\nOk(vec![{members}])\n}}\n"
        ))
    }

    pub fn held_table(
        source: &str,
        path: &str,
        saved: &std::collections::BTreeSet<String>,
    ) -> Result<String, Failure> {
        RustHeldFields::table(source, path, saved)
    }

    pub fn supports_arc(source: &str, path: &str, exposed: bool) -> Result<bool, Failure> {
        let wanted = declared_service(path, source);
        let (name, body) = block_named(source, "struct", wanted.as_deref())
            .ok_or_else(|| unnamed_service(path, wanted.as_deref(), "struct"))?;
        let collaborators =
            yckr_core::rust_collaborators::RustCollaborators::declared_beside(&name, source);
        let has_setters = rust_struct_fields(body)
            .iter()
            .any(|member| !collaborators.holds(member.declared_type.as_deref()));
        let masked = yckr_core::source_mask::masked_source(std::path::Path::new(path), source)?;
        let mutates = blocks(&masked, "impl")
            .iter()
            .filter(|(header, _)| header.trim() == name)
            .any(|(_, body)| body.contains("&mut self"));
        Ok(![mutates, [has_setters, exposed] == [true; 2]].contains(&true))
    }
}
