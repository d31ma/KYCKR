use super::{
    EgressResolver, HostTrialList, HostTrials, RuntimeHostEntry, RuntimeHostFile, RuntimeHostGroup,
};
use crate::Failure;
use crate::KyckrCode;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use yckr_core::failure::diagnostic;
use yckr_core::sorted_json::SortedJson;

type HostList = BTreeMap<(String, u16), bool>;

#[derive(Debug)]
pub struct RuntimeHosts {
    group: RuntimeHostGroup,
    hosts: RwLock<Arc<HostList>>,
    change: Mutex<()>,
    version: watch::Sender<u64>,
    trials: HostTrials,
}

impl RuntimeHosts {
    const FILE_CODE: u16 = 2220;
    const REFUSED_CODE: u16 = 2221;
    const MOST_CALLER_LENGTH: usize = 128;
    const CHANGED_EVENT: &'static str = "handler.outgoing_hosts_changed";
    const TRIED_EVENT: &'static str = "handler.outgoing_host_tried";
    const FILE_HINT: &'static str = "The server writes this file itself. Fix or remove it: every entry must be one exact host and an allowed port of the group, and the list must fit the group's most setting.";
    const REFUSED_HINT: &'static str = "Each entry must be one exact host name (no wildcard, no localhost name, no address written as a number) or an IP address inside the group's networks, with a port of the group. A loopback or LAN entry needs \"local\": true and a group with \"local\": true; metadata addresses and 169.254.0.0/16 are always refused. The list must have no repeats and fit the group's most setting. Nothing was changed.";

    pub fn open(group: RuntimeHostGroup) -> Result<Self, Failure> {
        let entries = RuntimeHostFile::read(group.file())
            .map_err(|error| Self::file_failure(&group, &error.to_string()))?;
        let accepted = Self::accepted(&group, &entries)
            .ok_or_else(|| Self::file_failure(&group, "an entry is not allowed"))?;
        Ok(Self::with(group, accepted))
    }

    pub(super) fn off() -> Self {
        Self::with(RuntimeHostGroup::default(), HostList::new())
    }

    #[must_use]
    pub fn group_name(&self) -> &str {
        self.group.name()
    }

    pub fn allows(&self, host: &str, port: u16) -> bool {
        let key = (RuntimeHostEntry::normal_host(host), port);
        self.current().contains_key(&key)
    }

    pub(super) fn is_marked(&self, host: &str, port: u16) -> bool {
        let key = (RuntimeHostEntry::normal_host(host), port);
        self.current().get(&key).copied().unwrap_or(false)
    }

    pub fn replace(&self, caller: &str, entries: &[RuntimeHostEntry]) -> Result<(), Failure> {
        let _change = self
            .change
            .lock()
            .map_err(|_| Self::refused("the list is locked after a failure"))?;
        let accepted = Self::accepted(&self.group, entries)
            .ok_or_else(|| Self::refused("an entry is not allowed"))?;
        RuntimeHostFile::write(self.group.file(), entries)
            .map_err(|error| Self::refused(&error.to_string()))?;
        let before = self.swap(accepted);
        self.report(caller, &before);
        Ok(())
    }

    pub(super) async fn candidates(
        &self,
        host: &str,
        port: u16,
        resolver: &EgressResolver,
    ) -> std::io::Result<Vec<SocketAddr>> {
        let host = RuntimeHostEntry::normal_host(host);
        let marked = self.is_marked(&host, port);
        let entry = RuntimeHostEntry::with_mark(&host, port, marked);
        self.entry_candidates(&entry, resolver).await
    }

    pub(super) async fn entry_candidates(
        &self,
        entry: &RuntimeHostEntry,
        resolver: &EgressResolver,
    ) -> std::io::Result<Vec<SocketAddr>> {
        let addresses = Self::literal_or_resolved(entry.host(), entry.port(), resolver).await?;
        Ok(self.kept(addresses, entry.is_local()))
    }

    pub(super) fn begin_trial(&self, key: [u8; 32]) -> Arc<HostTrialList> {
        self.trials.begin(key)
    }

    pub(super) fn trial(&self, key: &[u8; 32]) -> Option<Arc<HostTrialList>> {
        self.trials.find(key)
    }

    pub(super) fn end_trial(&self, key: &[u8; 32]) {
        self.trials.end(key);
    }

    pub(super) fn try_host(
        &self,
        list: &HostTrialList,
        entry: &RuntimeHostEntry,
        request_id: &str,
    ) -> Result<(), &'static str> {
        list.add(entry.clone(), |entries| self.group.accepts(entries))
            .then(|| self.report_trial(entry, request_id))
            .ok_or(Self::REFUSED_HINT)
    }

    pub(super) async fn removed(&self, host: &str, port: u16) {
        let mut changes = self.version.subscribe();
        self.wait_for_removal(&mut changes, host, port).await;
    }

    fn with(group: RuntimeHostGroup, hosts: HostList) -> Self {
        Self {
            group,
            hosts: RwLock::new(Arc::new(hosts)),
            change: Mutex::new(()),
            version: watch::Sender::new(0),
            trials: HostTrials::default(),
        }
    }

    fn accepted(group: &RuntimeHostGroup, entries: &[RuntimeHostEntry]) -> Option<HostList> {
        group.accepts(entries).then(|| {
            entries
                .iter()
                .map(|entry| (entry.key(), entry.is_local()))
                .collect()
        })
    }

    fn current(&self) -> Arc<HostList> {
        self.hosts
            .read()
            .map_or_else(|_| Arc::new(HostList::new()), |hosts| Arc::clone(&hosts))
    }

    fn swap(&self, accepted: HostList) -> Arc<HostList> {
        let before = self.current();
        let stored = self
            .hosts
            .write()
            .map(|mut hosts| *hosts = Arc::new(accepted));
        let _sent = stored.map(|()| self.version.send_modify(|version| *version += 1));
        before
    }

    async fn literal_or_resolved(
        host: &str,
        port: u16,
        resolver: &EgressResolver,
    ) -> std::io::Result<Vec<SocketAddr>> {
        if let Ok(address) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(address, port)]);
        }
        resolver.resolve(host, port).await
    }

    fn kept(&self, resolved: Vec<SocketAddr>, marked: bool) -> Vec<SocketAddr> {
        resolved
            .into_iter()
            .filter(|address| self.admits(address.ip(), marked))
            .collect()
    }

    fn admits(&self, address: IpAddr, marked: bool) -> bool {
        if marked {
            return self.group.admits_marked(address);
        }
        self.group.admits(address)
    }

    async fn wait_for_removal(&self, changes: &mut watch::Receiver<u64>, host: &str, port: u16) {
        while self.allows(host, port) && changes.changed().await.is_ok() {}
    }

    fn report(&self, caller: &str, before: &HostList) {
        let after = self.current();
        eprintln!(
            "{}",
            SortedJson::text(&serde_json::json!({
                "event": Self::CHANGED_EVENT,
                "at": Self::seconds_now(),
                "caller": caller.chars().take(Self::MOST_CALLER_LENGTH).collect::<String>(),
                "group": self.group.name(),
                "added": Self::missing_from(&after, before),
                "removed": Self::missing_from(before, &after),
            }))
        );
    }

    fn report_trial(&self, entry: &RuntimeHostEntry, request_id: &str) {
        eprintln!(
            "{}",
            SortedJson::text(&serde_json::json!({
                "event": Self::TRIED_EVENT,
                "at": Self::seconds_now(),
                "request": request_id,
                "group": self.group.name(),
                "host": entry.to_value(),
            }))
        );
    }

    fn missing_from(list: &HostList, other: &HostList) -> Vec<serde_json::Value> {
        list.iter()
            .filter(|(key, local)| other.get(*key) != Some(*local))
            .map(|((host, port), local)| serde_json::json!([host, port, local]))
            .collect()
    }

    fn seconds_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs())
    }

    fn file_failure(group: &RuntimeHostGroup, reason: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::FILE_CODE),
            format!(
                "The outgoing.runtime list {} cannot be used: {reason}.",
                group.file().display()
            ),
            Some(String::from(Self::FILE_HINT)),
            None,
        ))
    }

    fn refused(reason: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::REFUSED_CODE),
            format!("The new outgoing host list was refused: {reason}."),
            Some(String::from(Self::REFUSED_HINT)),
            None,
        ))
    }
}
