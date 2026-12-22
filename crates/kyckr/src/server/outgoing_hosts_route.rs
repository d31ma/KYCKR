use crate::handler::{RuntimeHostGroup, RuntimeHosts};
use crate::project::ScheduledWorker;
use crate::{Failure, KyckrCode};
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use yckr_core::failure::diagnostic;
use yckr_core::outgoing_hosts_rule::OutgoingHostsRule;
use yckr_core::plan::Route;

pub(in crate::server) struct OutgoingHostsRoute;

impl OutgoingHostsRoute {
    const CODE: u16 = 2220;
    const RUNTIME_POINTER: &'static str = "/yon/outgoing/runtime";
    const PORTS: &'static str = "ports";
    const MOST: &'static str = "most";
    const NETWORKS: &'static str = "networks";
    const FILE: &'static str = "file";
    const LOCAL: &'static str = "local";
    const KNOWN: [&'static str; 5] = [
        Self::PORTS,
        Self::MOST,
        Self::NETWORKS,
        Self::FILE,
        Self::LOCAL,
    ];
    const DEFAULT_PORT: u16 = 443;
    const DEFAULT_MOST: usize = 32;
    const FOLDER: &'static str = "data/outgoing";
    const EXTENSION: &'static str = "json";
    const RUNTIME_NAME: &'static str = "runtime";
    const NOT_OBJECT: &'static str = "outgoing.runtime must be an object of named groups";
    const NOT_ALLOWED: &'static str = "the operator did not allow it; start the server with --allow-runtime-hosts and the group name";
    const WRONG: &'static str = "a setting has the wrong type or is unknown";
    const MORE_THAN_ONE: &'static str =
        "this server serves only one allowed group for now; keep one group in outgoing.runtime";
    const NO_ROLE: &'static str =
        "it needs @Allow with a role; @Public and @SignedIn are not enough";
    const ROUTE_HINT: &'static str = "A @ChangesOutgoingHosts route names a group from outgoing.runtime that the operator allowed with --allow-runtime-hosts, and it needs @Allow with a role.";
    const WORKER_HINT: &'static str = "The changesOutgoingHosts setting of @Schedule names a group from outgoing.runtime that the operator allowed with --allow-runtime-hosts.";
    const HINT: &'static str = "A group takes ports, most, networks, file (a relative path inside the project) and local (true lets an admin list loopback or LAN entries that carry \"local\": true). The operator must also name the group with --allow-runtime-hosts.";

    pub(in crate::server) fn check(
        handler_json: Option<&str>,
        allowed: &[String],
        root: &Path,
    ) -> Result<Option<Arc<RuntimeHosts>>, Failure> {
        let groups = Self::groups(handler_json)?;
        let opened = groups
            .iter()
            .map(|(name, value)| Self::check_group(name, value, allowed, root))
            .collect::<Result<Vec<_>, _>>()?;
        Self::at_most_one(opened)
    }

    pub(in crate::server) fn check_routes<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        runtime: Option<&RuntimeHosts>,
    ) -> Result<(), Failure> {
        let served = runtime.map(RuntimeHosts::group_name);
        routes
            .into_iter()
            .try_for_each(|route| Self::check_route(route, served))
    }

    pub(in crate::server) fn check_workers(
        workers: &[ScheduledWorker],
        runtime: Option<&RuntimeHosts>,
    ) -> Result<(), Failure> {
        let served = runtime.map(RuntimeHosts::group_name);
        workers
            .iter()
            .try_for_each(|worker| Self::check_worker(worker, served))
    }

    fn check_worker(worker: &ScheduledWorker, served: Option<&str>) -> Result<(), Failure> {
        worker.changes_outgoing_hosts().map_or(Ok(()), |group| {
            Self::served(group, served).map_err(|reason| Self::worker_failure(worker, &reason))
        })
    }

    fn at_most_one(opened: Vec<RuntimeHosts>) -> Result<Option<Arc<RuntimeHosts>>, Failure> {
        if opened.len() > 1 {
            let names = opened
                .iter()
                .map(RuntimeHosts::group_name)
                .collect::<Vec<_>>();
            return Err(Self::failure(&names.join(", "), Self::MORE_THAN_ONE));
        }
        Ok(opened.into_iter().next().map(Arc::new))
    }

    fn check_route(route: &Route, served: Option<&str>) -> Result<(), Failure> {
        route
            .changes_outgoing_hosts
            .as_deref()
            .map_or(Ok(()), |group| Self::check_marked(route, group, served))
    }

    fn check_marked(route: &Route, group: &str, served: Option<&str>) -> Result<(), Failure> {
        Self::check_role(route)?;
        Self::check_served(route, group, served)
    }

    fn check_role(route: &Route) -> Result<(), Failure> {
        OutgoingHostsRule::may_change(&route.access)
            .then_some(())
            .ok_or_else(|| Self::route_failure(route, Self::NO_ROLE))
    }

    fn check_served(route: &Route, group: &str, served: Option<&str>) -> Result<(), Failure> {
        Self::served(group, served).map_err(|reason| Self::route_failure(route, &reason))
    }

    fn served(group: &str, served: Option<&str>) -> Result<(), String> {
        (served == Some(group)).then_some(()).ok_or_else(|| {
            format!(
                "the group {group:?} is not declared in outgoing.runtime and allowed with --allow-runtime-hosts"
            )
        })
    }

    fn groups(handler_json: Option<&str>) -> Result<Map<String, Value>, Failure> {
        let runtime = Self::document(handler_json)
            .pointer(Self::RUNTIME_POINTER)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        runtime
            .as_object()
            .cloned()
            .ok_or_else(|| Self::failure(Self::RUNTIME_NAME, Self::NOT_OBJECT))
    }

    fn document(handler_json: Option<&str>) -> Value {
        handler_json
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    }

    fn check_group(
        name: &str,
        value: &Value,
        allowed: &[String],
        root: &Path,
    ) -> Result<RuntimeHosts, Failure> {
        Self::allowed_by_operator(name, allowed)?;
        let group = Self::group(name, value, root)?;
        RuntimeHosts::open(group)
    }

    fn allowed_by_operator(name: &str, allowed: &[String]) -> Result<(), Failure> {
        let named = allowed.iter().any(|group| group == name);
        named
            .then_some(())
            .ok_or_else(|| Self::failure(name, Self::NOT_ALLOWED))
    }

    fn group(name: &str, value: &Value, root: &Path) -> Result<RuntimeHostGroup, Failure> {
        let fields = Self::fields(name, value)?;
        let ports = Self::ports(name, fields.get(Self::PORTS))?;
        let most = Self::most(name, fields.get(Self::MOST))?;
        let networks = Self::networks(name, fields.get(Self::NETWORKS))?;
        let file = Self::file(name, fields.get(Self::FILE), root)?;
        let local = Self::local(name, fields.get(Self::LOCAL))?;
        let network_names = networks.iter().map(String::as_str).collect::<Vec<_>>();
        let group = RuntimeHostGroup::new(name, &ports, most, &network_names, file)?;
        Ok(Self::with_local(group, local))
    }

    fn local(name: &str, value: Option<&Value>) -> Result<bool, Failure> {
        value.map_or(Ok(false), |value| {
            value.as_bool().ok_or_else(|| Self::wrong(name))
        })
    }

    fn with_local(group: RuntimeHostGroup, local: bool) -> RuntimeHostGroup {
        if local {
            return group.with_local_entries();
        }
        group
    }

    fn fields<'a>(name: &str, value: &'a Value) -> Result<&'a Map<String, Value>, Failure> {
        value
            .as_object()
            .filter(|fields| Self::only_known(fields))
            .ok_or_else(|| Self::wrong(name))
    }

    fn only_known(fields: &Map<String, Value>) -> bool {
        fields.keys().all(|key| Self::KNOWN.contains(&key.as_str()))
    }

    fn ports(name: &str, value: Option<&Value>) -> Result<Vec<u16>, Failure> {
        value.map_or_else(
            || Ok(vec![Self::DEFAULT_PORT]),
            |value| Self::list(name, value, Self::port),
        )
    }

    fn list<T>(
        name: &str,
        value: &Value,
        read: fn(&Value) -> Option<T>,
    ) -> Result<Vec<T>, Failure> {
        let entries = value.as_array().ok_or_else(|| Self::wrong(name))?;
        entries
            .iter()
            .map(|entry| read(entry).ok_or_else(|| Self::wrong(name)))
            .collect()
    }

    fn port(value: &Value) -> Option<u16> {
        value.as_u64().and_then(|port| u16::try_from(port).ok())
    }

    fn text(value: &Value) -> Option<String> {
        value.as_str().map(str::to_owned)
    }

    fn most(name: &str, value: Option<&Value>) -> Result<usize, Failure> {
        value.map_or(Ok(Self::DEFAULT_MOST), |value| Self::count(name, value))
    }

    fn count(name: &str, value: &Value) -> Result<usize, Failure> {
        value
            .as_u64()
            .and_then(|most| usize::try_from(most).ok())
            .ok_or_else(|| Self::wrong(name))
    }

    fn networks(name: &str, value: Option<&Value>) -> Result<Vec<String>, Failure> {
        value.map_or_else(
            || Ok(Vec::new()),
            |value| Self::list(name, value, Self::text),
        )
    }

    fn file(name: &str, value: Option<&Value>, root: &Path) -> Result<PathBuf, Failure> {
        value.map_or_else(
            || Ok(Self::default_file(name, root)),
            |value| Self::named_file(name, value, root),
        )
    }

    fn default_file(name: &str, root: &Path) -> PathBuf {
        root.join(Self::FOLDER)
            .join(name)
            .with_extension(Self::EXTENSION)
    }

    fn named_file(name: &str, value: &Value, root: &Path) -> Result<PathBuf, Failure> {
        value
            .as_str()
            .map(Path::new)
            .filter(|path| Self::inside_project(path))
            .map(|path| root.join(path))
            .ok_or_else(|| Self::wrong(name))
    }

    fn inside_project(path: &Path) -> bool {
        path.components().all(Self::is_normal)
    }

    fn is_normal(component: Component<'_>) -> bool {
        matches!(component, Component::Normal(_))
    }

    fn wrong(name: &str) -> Failure {
        Self::failure(name, Self::WRONG)
    }

    fn route_failure(route: &Route, reason: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The route method '{}' cannot change outgoing hosts: {reason}.",
                route.method
            ),
            Some(String::from(Self::ROUTE_HINT)),
            None,
        ))
    }

    fn worker_failure(worker: &ScheduledWorker, reason: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The worker '{}' cannot change outgoing hosts: {reason}.",
                worker.relative()
            ),
            Some(String::from(Self::WORKER_HINT)),
            None,
        ))
    }

    fn failure(name: &str, reason: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!("The outgoing.runtime group {name:?} cannot start: {reason}."),
            Some(String::from(Self::HINT)),
            None,
        ))
    }
}
