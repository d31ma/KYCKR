use super::{
    EgressAddress, EgressPrivateReport, EgressRefusalReport, EgressResolver, EgressTarget,
    HostTrialList, RuntimeHostEntry, RuntimeHosts,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpStream;
use yckr_core::safety::DeclaredHosts;

#[derive(Debug)]
pub(super) struct EgressRules {
    hosts: DeclaredHosts,
    resolver: EgressResolver,
    report: EgressPrivateReport,
    refusals: EgressRefusalReport,
    runtime: Arc<RuntimeHosts>,
}

impl EgressRules {
    pub(super) fn new(hosts: DeclaredHosts, resolver: EgressResolver) -> Self {
        Self {
            hosts,
            resolver,
            report: EgressPrivateReport::default(),
            refusals: EgressRefusalReport::default(),
            runtime: Arc::new(RuntimeHosts::off()),
        }
    }

    pub(super) fn with_runtime(self, runtime: Arc<RuntimeHosts>) -> Self {
        Self { runtime, ..self }
    }

    pub(super) fn allows(&self, host: &str, port: u16) -> bool {
        self.listed_or_added(host, port)
    }

    pub(super) fn may_be_local(&self, host: &str, port: u16) -> bool {
        [self.hosts.allows(host), self.runtime.is_marked(host, port)].contains(&true)
    }

    pub(super) async fn candidates(
        &self,
        host: &str,
        port: u16,
    ) -> std::io::Result<Vec<SocketAddr>> {
        self.listed_or_runtime_candidates(host, port).await
    }

    pub(super) fn trial(
        &self,
        target: &EgressTarget,
    ) -> Option<(Arc<HostTrialList>, RuntimeHostEntry)> {
        let list = self.runtime.trial(target.trial_key.as_ref()?)?;
        let entry = list.entry(&target.host, target.port)?;
        Some((list, entry))
    }

    pub(super) async fn trial_candidates(
        &self,
        entry: &RuntimeHostEntry,
    ) -> std::io::Result<Vec<SocketAddr>> {
        self.runtime.entry_candidates(entry, &self.resolver).await
    }

    pub(super) async fn removed(&self, host: &str, port: u16) {
        self.removed_unless_listed(host, port).await;
    }

    pub(super) const fn hosts(&self) -> &DeclaredHosts {
        &self.hosts
    }

    pub(super) const fn refusals(&self) -> &EgressRefusalReport {
        &self.refusals
    }

    pub(super) async fn resolve(&self, host: &str, port: u16) -> std::io::Result<Vec<SocketAddr>> {
        self.resolver.resolve(host, port).await
    }

    pub(super) fn note_connection(&self, host: &str, stream: &TcpStream) {
        let private = stream
            .peer_addr()
            .ok()
            .filter(|peer| self.hosts.private().admits(host, peer.ip()));
        let _noted = private.map(|peer| self.report.note(host, peer));
    }

    fn listed_or_added(&self, host: &str, port: u16) -> bool {
        self.hosts.allows(host) || self.runtime.allows(host, port)
    }

    async fn listed_or_runtime_candidates(
        &self,
        host: &str,
        port: u16,
    ) -> std::io::Result<Vec<SocketAddr>> {
        if self.hosts.allows(host) {
            return EgressAddress::candidates(host, port, self).await;
        }
        self.runtime.candidates(host, port, &self.resolver).await
    }

    async fn removed_unless_listed(&self, host: &str, port: u16) {
        if self.hosts.allows(host) {
            return std::future::pending().await;
        }
        self.runtime.removed(host, port).await;
    }
}
