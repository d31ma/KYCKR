use crate::Failure;
use crate::behavior::ServiceRolesExt;
use serde_json::Value;
pub(crate) use yckr_core::planned_method::PlannedMethod;

pub(crate) trait PlannedMethodExt {
    fn rust_mapping_types(
        path: &std::path::Path,
        source: &str,
    ) -> Result<Vec<String>, crate::Failure> {
        Self::mapping_types(path, source)
    }

    fn mapping_types(path: &std::path::Path, source: &str) -> Result<Vec<String>, crate::Failure> {
        let source = crate::behavior::ServiceRoles::without_roles(path, source)?;
        let prepared = super::prepare(path, &source, "tac")?;
        Ok(prepared
            .into_iter()
            .flat_map(Self::prepared_mapping_types)
            .collect())
    }

    fn prepared_mapping_types(prepared: yckr_core::prepared::Prepared) -> Vec<String> {
        match prepared {
            yckr_core::prepared::Prepared::Erased(_) => Vec::new(),
            yckr_core::prepared::Prepared::Annotated(module) => module
                .types
                .into_iter()
                .flat_map(|kind| kind.methods)
                .flat_map(|method| Self::method_mapping_types(&method))
                .collect(),
        }
    }

    fn method_mapping_types(method: &yckr_core::behavior_module::Method) -> Vec<String> {
        method
            .metadata
            .get("mapping")
            .and_then(|policy| policy.get("result"))
            .and_then(Value::as_str)
            .map(|result| {
                method
                    .parameters
                    .iter()
                    .map(|parameter| parameter.type_source.clone())
                    .chain(std::iter::once(result.to_owned()))
                    .filter(|kind| yckr_core::rust_model_type::RustModelType::is_model(kind))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl PlannedMethodExt for PlannedMethod {}
