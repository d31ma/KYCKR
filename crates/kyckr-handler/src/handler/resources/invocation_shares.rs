use super::named_locks::NamedLocks;
use crate::handler::HostTrial;
use std::sync::Arc;

#[derive(Default)]
pub(in crate::handler) struct InvocationShares {
    pub(in crate::handler) locks: Option<Arc<NamedLocks>>,
    pub(in crate::handler) trial: Option<HostTrial>,
}

impl InvocationShares {
    pub(in crate::handler) const fn is_empty(&self) -> bool {
        self.locks.is_none() && self.trial.is_none()
    }
}
