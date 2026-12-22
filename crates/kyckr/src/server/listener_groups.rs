use super::DispatchRoute;
use super::listener_group::ListenerGroup;
use super::listener_settings::ListenerSettings;
use crate::Failure;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub(in crate::server) struct ListenerGroups {
    pub(in crate::server) groups: Vec<ListenerGroup>,
}

impl ListenerGroups {
    const POINTER: &'static str = "/yon/listeners";
    const SERVER_OWNER: &'static str = "the server";

    pub(in crate::server) fn read(
        handler_json: Option<&str>,
        taken_ports: &[u16],
    ) -> Result<Self, Failure> {
        let document = Self::document(handler_json);
        let groups = Self::parse_all(document.pointer(Self::POINTER))?;
        Self::check_ports(&groups, taken_ports)?;
        Self::check_controllers(&groups)?;
        Ok(Self { groups })
    }

    fn document(handler_json: Option<&str>) -> Value {
        handler_json
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    }

    fn parse_all(value: Option<&Value>) -> Result<Vec<ListenerGroup>, Failure> {
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        let members = value.as_object().ok_or_else(|| {
            ListenerSettings::refused("listeners must be an object of named listeners.")
        })?;
        members
            .iter()
            .map(|(name, value)| ListenerGroup::parse(name, value))
            .collect()
    }

    fn check_ports(groups: &[ListenerGroup], taken_ports: &[u16]) -> Result<(), Failure> {
        let mut used = Self::server_ports(taken_ports);
        groups
            .iter()
            .try_for_each(|group| Self::claim_port(&mut used, group))
    }

    fn server_ports(taken_ports: &[u16]) -> BTreeMap<u16, String> {
        taken_ports
            .iter()
            .filter(|port| **port != 0)
            .map(|port| (*port, String::from(Self::SERVER_OWNER)))
            .collect()
    }

    fn claim_port(used: &mut BTreeMap<u16, String>, group: &ListenerGroup) -> Result<(), Failure> {
        let owner = format!("listeners.{}.port", group.name);
        let Some(earlier) = used.insert(group.port, owner.clone()) else {
            return Ok(());
        };
        Err(ListenerSettings::refused(&format!(
            "{owner} {} is already used by {earlier}.",
            group.port
        )))
    }

    fn check_controllers(groups: &[ListenerGroup]) -> Result<(), Failure> {
        let mut owned = BTreeSet::new();
        groups
            .iter()
            .flat_map(|group| group.controllers.iter().map(move |name| (group, name)))
            .try_for_each(|(group, name)| Self::claim_controller(&mut owned, group, name))
    }

    fn claim_controller(
        owned: &mut BTreeSet<String>,
        group: &ListenerGroup,
        name: &str,
    ) -> Result<(), Failure> {
        if owned.insert(name.to_owned()) {
            return Ok(());
        }
        Err(ListenerSettings::refused(&format!(
            "listeners.{}.controllers names {name}, which another listener already serves.",
            group.name
        )))
    }

    pub(in crate::server) fn check_known(&self, routes: &[DispatchRoute]) -> Result<(), Failure> {
        let known: BTreeSet<String> = routes.iter().map(Self::controller).collect();
        self.check_known_names(&known)
    }

    fn check_known_names(&self, known: &BTreeSet<String>) -> Result<(), Failure> {
        self.groups
            .iter()
            .flat_map(|group| group.controllers.iter().map(move |name| (group, name)))
            .try_for_each(|(group, name)| Self::known_controller(known, group, name))
    }

    fn known_controller(
        known: &BTreeSet<String>,
        group: &ListenerGroup,
        name: &str,
    ) -> Result<(), Failure> {
        if known.contains(name) {
            return Ok(());
        }
        Err(ListenerSettings::refused(&format!(
            "listeners.{}.controllers names {name}, but no controller with routes has that name.",
            group.name
        )))
    }

    pub(in crate::server) fn main_routes(&self, routes: &[DispatchRoute]) -> Vec<DispatchRoute> {
        self.routes_without_owner(routes)
    }

    fn routes_without_owner(&self, routes: &[DispatchRoute]) -> Vec<DispatchRoute> {
        routes
            .iter()
            .filter(|route| self.owner_of(route).is_none())
            .cloned()
            .collect()
    }

    pub(in crate::server) fn group_routes(
        group: &ListenerGroup,
        routes: &[DispatchRoute],
    ) -> Vec<DispatchRoute> {
        Self::routes_of(group, routes)
    }

    fn routes_of(group: &ListenerGroup, routes: &[DispatchRoute]) -> Vec<DispatchRoute> {
        routes
            .iter()
            .filter(|route| group.owns(&Self::controller(route)))
            .cloned()
            .collect()
    }

    fn owner_of(&self, route: &DispatchRoute) -> Option<&ListenerGroup> {
        let controller = Self::controller(route);
        self.groups.iter().find(|group| group.owns(&controller))
    }

    fn controller(route: &DispatchRoute) -> String {
        Path::new(route.handler.relative_path())
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}
