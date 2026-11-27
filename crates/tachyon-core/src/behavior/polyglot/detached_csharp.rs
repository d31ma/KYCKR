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
            setups: DetachedCsharp::setups(module),
            methods: DetachedCsharp::methods(module),
            types: yckr_core::detached_csharp::types(module),
            test_context: DetachedCsharp::test_context(module),
        })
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
            &DetachedCsharp::entities(module),
            &yckr_core::detached_csharp::policies(module),
        ))
    }
}

impl DetachedCsharpExt for DetachedCsharp {}
