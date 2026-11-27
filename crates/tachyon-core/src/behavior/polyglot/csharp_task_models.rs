use super::{Method, Module};
use crate::Failure;
use crate::behavior::HttpClientSourceExt;
use crate::companion::{CsharpTaskAnswer, CsharpTaskResult};
use crate::route_types::ModelTable;
use std::path::Path;
use yckr_core::prepared::Prepared;

pub(crate) struct CsharpTaskModels;

impl CsharpTaskModels {
    pub(crate) fn lower(
        path: &Path,
        source: &str,
        models: &ModelTable,
    ) -> Result<Option<String>, Failure> {
        Self::prepared(path, source, models)
    }

    pub(crate) fn codec() -> &'static str {
        include_str!("../../native/models/TacModels.cs")
    }

    fn prepared(path: &Path, source: &str, models: &ModelTable) -> Result<Option<String>, Failure> {
        let rewritten = yckr_core::http_client_source::HttpClientSource::rewrite(path, source)?;
        let written = rewritten.as_deref().unwrap_or(source);
        let roles = crate::behavior::ServiceRoles::read(path, written)?.source;
        let lowered = super::prepare(path, &roles, "tac")?
            .map(|prepared| {
                Self::lower_prepared(prepared, models).map_err(|message| {
                    yckr_core::module_failure::module_failure(path, source, message)
                })
            })
            .transpose()?;
        lowered.map_or_else(
            || Self::unheld_streams(path, source, rewritten.is_some()),
            |text| Ok(Some(text)),
        )
    }

    fn unheld_streams(path: &Path, source: &str, clients: bool) -> Result<Option<String>, Failure> {
        if !clients {
            return Ok(None);
        }
        yckr_core::http_client_source::HttpClientSource::without_clients(path, source)
    }

    fn lower_prepared(prepared: Prepared, models: &ModelTable) -> Result<String, String> {
        match prepared {
            yckr_core::prepared::Prepared::Erased(erased) => Ok(erased),
            yckr_core::prepared::Prepared::Annotated(mut module) => {
                yckr_core::csharp_task_models::describe(&mut module, models)?;
                super::csharp::lower(&module)
            }
        }
    }
}
