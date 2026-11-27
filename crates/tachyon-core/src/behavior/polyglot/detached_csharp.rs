use super::super::testing::polyglot_unit;
use super::{Method, Module, PlannedMethod, PlannedType, Type, csharp};
use serde_json::{Map, Value};
use yckr_core::mapper;
use yckr_core::sorted_json::SortedJson;

pub(crate) use yckr_core::detached_csharp::DetachedCsharp;
pub(crate) trait DetachedCsharpExt
where
    Self: Sized,
{
    fn of(module: &Module) -> Result<DetachedCsharp, String> {
        let lowered = csharp::lower(module)?;
        Ok(DetachedCsharp {
            lowered,
            runtime: Self::runtime(module),
            setups: Self::setups(module),
            methods: Self::methods(module),
            types: yckr_core::detached_csharp::types(module),
            test_context: Self::test_context(module),
        })
    }

    fn test_context(module: &Module) -> String {
        module
            .types
            .iter()
            .find_map(polyglot_unit)
            .map(|unit| yckr_core::csharp::test_context(&unit))
            .unwrap_or_default()
    }

    fn page_socket_runtime(path: &std::path::Path) -> String {
        let module_id = yckr_core::module_id::module_id(path);
        yckr_core::detached_csharp::configured(&csharp::runtime(
            &module_id,
            yckr_core::detached_csharp_consts::TAC,
            yckr_core::detached_csharp_consts::NO_REGISTRY,
            yckr_core::detached_csharp_consts::CONFIGURATIONS_CALL,
            "",
            "",
        ))
    }

    fn runtime(module: &Module) -> String {
        yckr_core::detached_csharp::configured(&csharp::runtime(
            &module.module_id,
            &module.environment,
            &yckr_core::detached_csharp::registry(module),
            yckr_core::detached_csharp_consts::CONFIGURATIONS_CALL,
            &Self::entities(module),
            &yckr_core::detached_csharp::policies(module),
        ))
    }

    fn entities(module: &Module) -> String {
        module.types.iter().filter_map(Self::entity_line).collect()
    }

    fn entity_line(type_declaration: &Type) -> Option<String> {
        let entity = type_declaration.entity.as_ref()?;
        let mapping = yckr_core::csharp::entity_mapping(type_declaration, entity);
        Some(yckr_core::detached_csharp::named_line(
            "entity",
            &type_declaration.name,
            &mapping,
        ))
    }

    fn setups(module: &Module) -> String {
        let lines: String = module
            .types
            .iter()
            .filter(|type_declaration| type_declaration.configuration)
            .map(yckr_core::csharp::configuration_line)
            .collect();
        let storage = yckr_core::detached_csharp::storage(module);
        format!(
            "static class BehaviorSetups {{\n    \
             [System.Runtime.CompilerServices.ModuleInitializer]\n    \
             internal static void Register() {{ Behaviors.Configurations = Configure;{storage} }}\n    \
             static BehaviorAdapters Configure(System.Type configuration, BehaviorExecution execution) {{\n{lines}return null;\n    }}\n}}\n"
        )
    }

    fn methods(module: &Module) -> Vec<PlannedMethod> {
        module
            .types
            .iter()
            .flat_map(|type_declaration| {
                type_declaration
                    .methods
                    .iter()
                    .filter(|method| !method.metadata.is_empty())
                    .map(move |method| Self::planned_method(module, type_declaration, method))
            })
            .collect()
    }

    fn planned_method(module: &Module, type_declaration: &Type, method: &Method) -> PlannedMethod {
        PlannedMethod {
            owner: type_declaration.name.clone(),
            name: method.name.clone(),
            line: yckr_core::detached_csharp::line(module, method.signature.start),
            parameters: method
                .parameters
                .iter()
                .map(|parameter| parameter.name.clone())
                .collect(),
            metadata: method.metadata.clone(),
            declared: method.declared,
            asynchronous: method.asynchronous,
            mapped_argument: yckr_core::detached_csharp::mapped_argument(method),
        }
    }
}

impl DetachedCsharpExt for DetachedCsharp {}
