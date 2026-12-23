use crate::ApplicationConfig;
use serde_json::Value;
use yckr_core::safety::DeclaredHosts;

pub(in crate::server) struct ApplicationHosts;

impl ApplicationHosts {
    const POINTER: &'static str = "/yon/outgoing/hosts";
    const SETTING: &'static str = "outgoing.hosts in server/application.json (yon.outgoing.hosts)";

    pub(in crate::server) fn declared(application: &ApplicationConfig) -> DeclaredHosts {
        let hosts = Self::listed(application).unwrap_or_default();
        DeclaredHosts::named(&hosts, Self::SETTING)
            .with_private(application.private_hosts().clone())
    }

    fn listed(application: &ApplicationConfig) -> Option<Vec<String>> {
        let document = serde_json::from_str::<Value>(application.handler_json()?).ok()?;
        DeclaredHosts::stored_hosts(&document, Self::POINTER)
    }
}
