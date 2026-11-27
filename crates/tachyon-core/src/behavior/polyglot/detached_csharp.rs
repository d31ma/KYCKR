use dyckr::mapper;
use super::super::testing::polyglot_unit;
use super::{Method, Module, PlannedMethod, PlannedType, Type, csharp};
use dyckr::sorted_json::SortedJson;
use serde_json::{Map, Value};

pub(crate) struct DetachedCsharp {
    pub(crate) lowered: String,
    pub(crate) runtime: String,
    pub(crate) setups: String,
    pub(crate) methods: Vec<PlannedMethod>,
    pub(crate) types: Vec<PlannedType>,
    pub(crate) test_context: String,
}

impl DetachedCsharp {


    pub(super) fn of(module: &Module) -> Result<Self, String> {
        let lowered = csharp::lower(module)?;
        Ok(Self {
            lowered,
            runtime: Self::runtime(module),
            setups: Self::setups(module),
            methods: Self::methods(module),
            types: dyckr::detached_csharp::types(module),
            test_context: Self::test_context(module),
        })
    }

    pub(crate) fn with_lowered(self, lowered: String) -> Self {
        Self { lowered, ..self }
    }

    pub(crate) fn plain(lowered: String) -> Self {
        Self {
            lowered,
            runtime: String::new(),
            setups: String::new(),
            methods: Vec::new(),
            types: Vec::new(),
            test_context: String::new(),
        }
    }

    pub(crate) fn without_page_storage(self) -> Self {
        let setups = self.setups.replace(dyckr::detached_csharp_consts::PAGE_STORAGE, dyckr::detached_csharp_consts::NO_STORAGE);
        Self { setups, ..self }
    }

    fn test_context(module: &Module) -> String {
        module
            .types
            .iter()
            .find_map(polyglot_unit)
            .map(|unit| csharp::test_context(&unit))
            .unwrap_or_default()
    }

    pub(crate) fn page_socket_runtime(path: &std::path::Path) -> String {
        let module_id = dyckr::module_id::module_id(path);
        dyckr::detached_csharp::configured(&csharp::runtime(
            &module_id,
            dyckr::detached_csharp_consts::TAC,
            dyckr::detached_csharp_consts::NO_REGISTRY,
            dyckr::detached_csharp_consts::CONFIGURATIONS_CALL,
            "",
            "",
        ))
    }

    fn runtime(module: &Module) -> String {
        dyckr::detached_csharp::configured(&csharp::runtime(
            &module.module_id,
            &module.environment,
            &dyckr::detached_csharp::registry(module),
            dyckr::detached_csharp_consts::CONFIGURATIONS_CALL,
            &Self::entities(module),
            &dyckr::detached_csharp::policies(module),
        ))
    }




    fn entities(module: &Module) -> String {
        module.types.iter().filter_map(Self::entity_line).collect()
    }

    fn entity_line(type_declaration: &Type) -> Option<String> {
        let entity = type_declaration.entity.as_ref()?;
        let mapping = csharp::entity_mapping(type_declaration, entity);
        Some(dyckr::detached_csharp::named_line("entity", &type_declaration.name, &mapping))
    }






    fn setups(module: &Module) -> String {
        let lines: String = module
            .types
            .iter()
            .filter(|type_declaration| type_declaration.configuration)
            .map(csharp::configuration_line)
            .collect();
        let storage = dyckr::detached_csharp::storage(module);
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
            line: dyckr::detached_csharp::line(module, method.signature.start),
            parameters: method
                .parameters
                .iter()
                .map(|parameter| parameter.name.clone())
                .collect(),
            metadata: method.metadata.clone(),
            declared: method.declared,
            asynchronous: method.asynchronous,
            mapped_argument: dyckr::detached_csharp::mapped_argument(method),
        }
    }




}
