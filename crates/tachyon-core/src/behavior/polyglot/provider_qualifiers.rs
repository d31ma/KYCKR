use crate::Failure;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) struct ProviderQualifiers;

impl ProviderQualifiers {
    pub(crate) fn read(path: &Path, source: &str, class: &str) -> Result<Value, Failure> {
        let prepared = super::prepare(path, source, "tac")?;
        Ok(Self::prepared(prepared.as_ref(), class))
    }
    fn prepared(prepared: Option<&yckr_core::prepared::Prepared>, class: &str) -> Value {
        yckr_core::provider_qualifiers::prepared(prepared, class)
    }
}
