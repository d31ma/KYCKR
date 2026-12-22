use super::listener_settings::ListenerSettings;
use crate::Failure;
use serde_json::{Map, Value};
use std::net::IpAddr;
use yckr_core::safety::AppOrigins;

#[derive(Clone, Debug)]
pub(in crate::server) struct ListenerGroup {
    pub(in crate::server) name: String,
    pub(in crate::server) host: IpAddr,
    pub(in crate::server) port: u16,
    pub(in crate::server) controllers: Vec<String>,
    pub(in crate::server) hosts: Vec<String>,
    pub(in crate::server) origins: AppOrigins,
}

impl ListenerGroup {
    const MEMBERS: [&'static str; 5] = ["host", "port", "controllers", "hosts", "origins"];
    const LOOPBACK: [u8; 4] = [127, 0, 0, 1];

    pub(in crate::server) fn parse(name: &str, value: &Value) -> Result<Self, Failure> {
        let members = ListenerSettings::object(name, value)?;
        ListenerSettings::only_known(name, members, &Self::MEMBERS)?;
        Self::from_members(name, members)
    }

    fn from_members(name: &str, members: &Map<String, Value>) -> Result<Self, Failure> {
        Ok(Self {
            name: name.to_owned(),
            host: ListenerSettings::host(name, members.get("host"), Self::LOOPBACK.into())?,
            port: ListenerSettings::port(name, members.get("port"))?,
            controllers: ListenerSettings::names(name, "controllers", members.get("controllers"))?,
            hosts: ListenerSettings::names(name, "hosts", members.get("hosts"))?,
            origins: ListenerSettings::origins(name, members.get("origins"))?,
        })
    }

    pub(in crate::server) fn owns(&self, controller: &str) -> bool {
        self.controllers.iter().any(|owned| owned == controller)
    }

    pub(in crate::server) fn server_name(&self) -> String {
        format!("{} listener", self.name)
    }
}
