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
                Self::describe(&mut module, models)?;
                super::csharp::lower(&module)
            }
        }
    }

    fn describe(module: &mut Module, models: &ModelTable) -> Result<(), String> {
        for declared in &mut module.types {
            Self::describe_methods(&mut declared.methods, models)?;
        }
        Ok(())
    }

    fn describe_methods(methods: &mut [Method], models: &ModelTable) -> Result<(), String> {
        for method in methods {
            Self::describe_method(method, models)?;
        }
        Ok(())
    }

    fn describe_method(method: &mut Method, models: &ModelTable) -> Result<(), String> {
        (!method.metadata.is_empty())
            .then_some(method)
            .map(|selected| Self::describe_result(selected, models))
            .transpose()
            .map(|_| ())
    }

    fn describe_result(method: &mut Method, models: &ModelTable) -> Result<(), String> {
        CsharpTaskResult::model(&method.return_type, models)?
            .map(|answer| Self::describe_model(method, &answer))
            .transpose()
            .map(|_| ())
    }

    fn describe_model(method: &mut Method, answer: &CsharpTaskAnswer) -> Result<(), String> {
        Self::require_exchange(method)?;
        method
            .metadata
            .insert("tacModelResult".to_owned(), answer.metadata());
        Ok(())
    }

    fn require_exchange(method: &Method) -> Result<(), String> {
        if !method.asynchronous
            || method
                .metadata
                .get("httpExchange")
                .and_then(|exchange| exchange.get("generated"))
                .is_none()
        {
            return Err("C# annotated Task or ValueTask of a model, list or plain value currently requires a generated HTTPClient exchange; other DTO behaviors remain unsupported.".to_owned());
        }
        Ok(())
    }
}
