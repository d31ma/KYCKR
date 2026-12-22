use crate::{Failure, KyckrCode};
use serde_json::{Map, Value};
use std::net::IpAddr;
use yckr_core::failure::diagnostic;
use yckr_core::safety::{AppOrigins, ServerHost};

pub(in crate::server) struct ListenerSettings;

impl ListenerSettings {
    pub(in crate::server) const CODE: u16 = 2010;
    const HELP: &'static str = "Each listener is an object with port, controllers and hosts, and may add host and origins. See docs/APPLICATION_CONFIGURATION.md.";

    pub(in crate::server) fn object<'a>(
        name: &str,
        value: &'a Value,
    ) -> Result<&'a Map<String, Value>, Failure> {
        value
            .as_object()
            .ok_or_else(|| Self::refused(&format!("listeners.{name} must be an object.")))
    }

    pub(in crate::server) fn only_known(
        name: &str,
        members: &Map<String, Value>,
        known: &[&str],
    ) -> Result<(), Failure> {
        let unknown = Self::first_unknown(members, known);
        Self::refuse_unknown(name, unknown)
    }

    fn first_unknown<'a>(members: &'a Map<String, Value>, known: &[&str]) -> Option<&'a String> {
        members.keys().find(|key| !known.contains(&key.as_str()))
    }

    fn refuse_unknown(name: &str, unknown: Option<&String>) -> Result<(), Failure> {
        match unknown {
            None => Ok(()),
            Some(key) => Err(Self::refused(&format!(
                "listeners.{name}.{key} is not a listener setting."
            ))),
        }
    }

    pub(in crate::server) fn host(
        name: &str,
        value: Option<&Value>,
        default: IpAddr,
    ) -> Result<IpAddr, Failure> {
        Self::host_or(name, value, default)
    }

    fn host_or(name: &str, value: Option<&Value>, default: IpAddr) -> Result<IpAddr, Failure> {
        value.map_or(Ok(default), |value| Self::written_host(name, value))
    }

    fn written_host(name: &str, value: &Value) -> Result<IpAddr, Failure> {
        value
            .as_str()
            .and_then(ServerHost::parse)
            .map(|host| host.address())
            .ok_or_else(|| Self::refused(&format!("listeners.{name}.host must be an IP address.")))
    }

    pub(in crate::server) fn port(name: &str, value: Option<&Value>) -> Result<u16, Failure> {
        Self::port_number(name, value)
    }

    fn port_number(name: &str, value: Option<&Value>) -> Result<u16, Failure> {
        value
            .and_then(Value::as_u64)
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port != 0)
            .ok_or_else(|| {
                Self::refused(&format!(
                    "listeners.{name}.port must be a number from 1 to 65535."
                ))
            })
    }

    pub(in crate::server) fn names(
        name: &str,
        member: &str,
        value: Option<&Value>,
    ) -> Result<Vec<String>, Failure> {
        Self::listed_names(name, member, value)
    }

    fn listed_names(
        name: &str,
        member: &str,
        value: Option<&Value>,
    ) -> Result<Vec<String>, Failure> {
        Self::texts(value)
            .filter(|texts| !texts.is_empty())
            .ok_or_else(|| {
                Self::refused(&format!(
                    "listeners.{name}.{member} must be a list of at least one name."
                ))
            })
    }

    pub(in crate::server) fn origins(
        name: &str,
        value: Option<&Value>,
    ) -> Result<AppOrigins, Failure> {
        Self::listed_origins(name, value)
    }

    fn listed_origins(name: &str, value: Option<&Value>) -> Result<AppOrigins, Failure> {
        let texts = value.map_or(Some(Vec::new()), |value| Self::texts(Some(value)));
        texts
            .and_then(|texts| {
                AppOrigins::parse(&texts.iter().map(String::as_str).collect::<Vec<_>>())
            })
            .ok_or_else(|| {
                Self::refused(&format!(
                    "listeners.{name}.origins must list origins written as scheme://host[:port]."
                ))
            })
    }

    fn texts(value: Option<&Value>) -> Option<Vec<String>> {
        value?
            .as_array()?
            .iter()
            .map(|entry| entry.as_str().map(str::to_owned))
            .collect()
    }

    pub(in crate::server) fn refused(message: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            String::from(message),
            Some(String::from(Self::HELP)),
            None,
        ))
    }
}
