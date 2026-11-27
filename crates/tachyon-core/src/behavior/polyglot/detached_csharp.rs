use dyckr::mapper;
use super::super::testing::polyglot_unit;
use super::{Method, Module, PlannedMethod, PlannedType, Type, csharp};
use dyckr::sorted_json::SortedJson;
use serde_json::{Map, Value};

pub(crate) use dyckr::detached_csharp::DetachedCsharp;
pub(crate) trait DetachedCsharpExt where Self: Sized {


    fn of(module: &Module) -> Result<DetachedCsharp, String> {
        let lowered = csharp::lower(module)?;
        Ok(DetachedCsharp {
            lowered,
            runtime: Self::runtime(module),
            setups: DetachedCsharp::setups(module),
            methods: DetachedCsharp::methods(module),
            types: dyckr::detached_csharp::types(module),
            test_context: DetachedCsharp::test_context(module),
        })
    }





    fn page_socket_runtime(path: &std::path::Path) -> String {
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
            &DetachedCsharp::entities(module),
            &dyckr::detached_csharp::policies(module),
        ))
    }


















}

impl DetachedCsharpExt for DetachedCsharp {}
