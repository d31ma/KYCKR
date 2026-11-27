use crate::Failure;
use serde_json::Value;
use std::path::Path;

pub(crate) struct ProviderQualifiers;

impl ProviderQualifiers {
    pub(crate) fn read(path: &Path, source: &str, class: &str) -> Result<Value, Failure> {
        let prepared = super::prepare(path, source, "tac")?;
        Ok(yckr_core::provider_qualifiers::ProviderQualifiers::read(
            prepared.as_ref(),
            class,
        ))
    }
}
