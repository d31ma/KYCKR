use super::{EgressRules, EgressTarget, HostTrialList, RuntimeHostEntry};
use std::net::SocketAddr;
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
        self.trial.is_some() || self.rules.allows(&self.target.host, self.target.port)
    }

    pub(super) async fn candidates(&self) -> std::io::Result<Vec<SocketAddr>> {
        match &self.trial {
            Some((_, entry)) => self.rules.trial_candidates(entry).await,
            None => {
                self.rules
                    .candidates(&self.target.host, self.target.port)
                    .await
            }
        }
    }

    pub(super) async fn removed(&self) {
        match &self.trial {
            Some((list, _)) => list.ended().await,
            None => {
                self.rules
                    .removed(&self.target.host, self.target.port)
                    .await;
            }
        }
    }
}
