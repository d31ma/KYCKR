use super::{EgressAddress, EgressRules, EgressTarget, HostTrialList, RuntimeHostEntry};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

pub(super) struct EgressPass<'a> {
    rules: &'a EgressRules,
    target: &'a EgressTarget,
    trial: Option<(Arc<HostTrialList>, RuntimeHostEntry)>,
}

impl<'a> EgressPass<'a> {
    pub(super) fn of(target: &'a EgressTarget, rules: &'a EgressRules) -> Self {
        Self {
            rules,
            target,
            trial: rules.trial(target),
        }
    }

    pub(super) const fn rules(&self) -> &EgressRules {
        self.rules
    }

    pub(super) const fn target(&self) -> &EgressTarget {
        self.target
    }

    pub(super) fn allows(&self) -> bool {
        let listed = self.rules.allows(&self.target.host, self.target.port);
        [self.trial.is_some(), listed].contains(&true)
    }

    pub(super) async fn candidates(&self) -> std::io::Result<Vec<SocketAddr>> {
        let mut addresses = self.trial_or_listed_candidates().await?;
        addresses.retain(|address| !EgressAddress::is_link_local_v4(address.ip()));
        Ok(addresses)
    }

    pub(super) fn fitting_the_form(&self, mut addresses: Vec<SocketAddr>) -> Vec<SocketAddr> {
        addresses.retain(|address| self.fits_the_form(address.ip()));
        addresses
    }

    pub(super) fn admits_clear_text(&self, address: IpAddr) -> bool {
        [self.may_be_local(), EgressAddress::is_public(address)] == [true, false]
    }

    pub(super) async fn removed(&self) {
        self.trial_ended_or_host_removed().await;
    }

    fn fits_the_form(&self, address: IpAddr) -> bool {
        [self.target.tunnel, self.admits_clear_text(address)].contains(&true)
    }

    fn may_be_local(&self) -> bool {
        self.trial.as_ref().map_or_else(
            || self.rules.may_be_local(&self.target.host, self.target.port),
            |(_, entry)| entry.is_local(),
        )
    }

    async fn trial_or_listed_candidates(&self) -> std::io::Result<Vec<SocketAddr>> {
        let (host, port) = (&self.target.host, self.target.port);
        match &self.trial {
            Some((_, entry)) => self.rules.trial_candidates(entry).await,
            None => self.rules.candidates(host, port).await,
        }
    }

    async fn trial_ended_or_host_removed(&self) {
        let (host, port) = (&self.target.host, self.target.port);
        match &self.trial {
            Some((list, _)) => list.ended().await,
            None => self.rules.removed(host, port).await,
        }
    }
}
