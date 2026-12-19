use super::{EgressPrivateReport, EgressRefusalReport, EgressResolver};
use std::net::SocketAddr;
use tokio::net::TcpStream;
use yckr_core::safety::DeclaredHosts;

#[derive(Debug)]
pub(super) struct EgressRules {
    hosts: DeclaredHosts,
    resolver: EgressResolver,
    report: EgressPrivateReport,
    refusals: EgressRefusalReport,
}

impl EgressRules {
    pub(super) fn new(hosts: DeclaredHosts, resolver: EgressResolver) -> Self {
        Self {
            hosts,
            resolver,
            report: EgressPrivateReport::default(),
            refusals: EgressRefusalReport::default(),
        }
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
}
