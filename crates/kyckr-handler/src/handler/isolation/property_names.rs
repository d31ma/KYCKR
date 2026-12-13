use serde_json::Value;
use std::ffi::OsString;

pub(super) struct PropertyNames;

impl PropertyNames {
    pub(super) const MODE: &str = "handlers.isolation.mode";
    pub(super) const DRIVER: &str = "handlers.isolation.firecracker.driver";
    pub(super) const POOL: &str = "handlers.isolation.firecracker.pool";
    pub(super) const VCPUS: &str = "handlers.isolation.firecracker.vcpus";
    pub(super) const MEMORY: &str = "handlers.isolation.firecracker.memorymib";
    pub(super) const EGRESS: &str = "handlers.isolation.firecracker.egress";
    pub(super) const WARM_MAX_REQUESTS: &str = "handlers.isolation.warm.maxrequests";
    pub(super) const WARM_IDLE_SECONDS: &str = "handlers.isolation.warm.idleseconds";
    const NAMESPACE: &str = "/yon/";
    const FIRECRACKER_ONLY: [&str; 5] = [
        Self::DRIVER,
        Self::POOL,
        Self::VCPUS,
        Self::MEMORY,
        Self::EGRESS,
    ];
    const WARM_ONLY: [&str; 2] = [Self::WARM_MAX_REQUESTS, Self::WARM_IDLE_SECONDS];

    pub(super) fn foreign_to(mode: &str) -> Vec<&'static str> {
        let firecracker = Self::FIRECRACKER_ONLY.as_slice();
        let warm = Self::WARM_ONLY.as_slice();
        let owned = [("firecracker", firecracker), ("warm", warm)];
        owned
            .into_iter()
            .filter(|(owner, _)| *owner != mode)
            .flat_map(|(_, names)| names.iter().copied())
            .collect()
    }

    pub(super) fn read(document: &Value, name: &str) -> Option<OsString> {
        let pointer = format!("{}{}", Self::NAMESPACE, name.replace('.', "/"));
        document.pointer(&pointer).map(Self::text_of)
    }

    fn text_of(value: &Value) -> OsString {
        match value {
            Value::String(text) => OsString::from(text),
            other => OsString::from(other.to_string()),
        }
    }
}
