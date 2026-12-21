use super::{EgressResolver, RuntimeHostFile, RuntimeHostGroup};
use crate::Failure;
use crate::KyckrCode;
use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use yckr_core::failure::diagnostic;
use yckr_core::sorted_json::SortedJson;

type HostList = BTreeSet<(String, u16)>;

#[derive(Debug)]
pub struct RuntimeHosts {
    group: RuntimeHostGroup,
    hosts: RwLock<Arc<HostList>>,
    change: Mutex<()>,
    version: watch::Sender<u64>,
}

impl RuntimeHosts {
    const FILE_CODE: u16 = 2220;
    const REFUSED_CODE: u16 = 2221;
    const MOST_CALLER_LENGTH: usize = 128;
    const CHANGED_EVENT: &'static str = "handler.outgoing_hosts_changed";
    const FILE_HINT: &'static str = "The server writes this file itself. Fix or remove it: every entry must be one exact host and an allowed port of the group, and the list must fit the group's most setting.";
    const REFUSED_HINT: &'static str = "Each entry must be one exact host name (no wildcard, no localhost name) or an IP address inside the group's networks, with a port of the group; the list must have no repeats and fit the group's most setting. Nothing was changed.";

    pub fn open(group: RuntimeHostGroup) -> Result<Self, Failure> {
        let entries = RuntimeHostFile::read(group.file())
            .map_err(|error| Self::file_failure(&group, &error.to_string()))?;
        let accepted = Self::accepted(&group, entries)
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
        let key = (host.to_owned(), port);
        self.current().contains(&key)
    }

    pub fn replace(&self, caller: &str, entries: &[(String, u16)]) -> Result<(), Failure> {
        let entries = Self::lowercase(entries);
        let _change = self
            .change
            .lock()
            .map_err(|_| Self::refused("the list is locked after a failure"))?;
        let accepted = Self::accepted(&self.group, entries.clone())
            .ok_or_else(|| Self::refused("an entry is not allowed"))?;
        RuntimeHostFile::write(self.group.file(), &entries)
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
        let addresses = Self::literal_or_resolved(host, port, resolver).await?;
        Ok(self.kept(addresses))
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
        }
    }

    fn accepted(group: &RuntimeHostGroup, entries: Vec<(String, u16)>) -> Option<HostList> {
        group
            .accepts(&entries)
            .then(|| entries.into_iter().collect())
    }

    fn lowercase(entries: &[(String, u16)]) -> Vec<(String, u16)> {
        entries
            .iter()
            .map(|(host, port)| (host.to_ascii_lowercase(), *port))
            .collect()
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

    fn kept(&self, resolved: Vec<SocketAddr>) -> Vec<SocketAddr> {
        resolved
            .into_iter()
            .filter(|address| self.group.admits(address.ip()))
            .collect()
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
                "added": after.difference(before).collect::<Vec<_>>(),
                "removed": before.difference(&after).collect::<Vec<_>>(),
            }))
        );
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
