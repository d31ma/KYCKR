use crate::declared_contract::DeclaredContract;
use std::path::Path;
use yckr_core::web_api_clients::WebApiClients;

pub(crate) struct BrowserApiFields;

impl BrowserApiFields {
    pub(crate) fn injected(path: &Path, source: &str) -> String {
        let browser_apis = WebApiClients::TYPE_NAMES.map(String::from);
        DeclaredContract::injected_with_remotes(path, source, &browser_apis, &[])
            .unwrap_or_else(|| source.to_owned())
    }
}
