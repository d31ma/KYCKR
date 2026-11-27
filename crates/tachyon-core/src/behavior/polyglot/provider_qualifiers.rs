use crate::Failure;
use serde_json::Value;
use std::path::Path;

pub(crate) struct ProviderQualifiers;

impl ProviderQualifiers {
    pub(crate) fn read(path: &Path, source: &str, class: &str) -> Result<Value, Failure> {
        yckr_core::provider_qualifiers::ProviderQualifiers::read_source(
            path,
            source,
            class,
            &|p, s, e| super::prepare(p, s, e),
        )
    }
}
