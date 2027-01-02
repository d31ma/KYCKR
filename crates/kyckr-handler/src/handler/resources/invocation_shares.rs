use super::local_socket_calls::LocalSocketCalls;
use super::named_locks::NamedLocks;
use crate::handler::HostTrial;
use std::sync::Arc;

#[derive(Default)]
pub(in crate::handler) struct InvocationShares {
    pub(in crate::handler) locks: Option<Arc<NamedLocks>>,
    pub(in crate::handler) trial: Option<HostTrial>,
    pub(in crate::handler) sockets: Option<LocalSocketCalls>,
}

impl InvocationShares {
    pub(in crate::handler) fn is_empty(&self) -> bool {
        let shared = [
            self.locks.is_some(),
            self.trial.is_some(),
            self.has_socket(),
        ];
        shared == [false; 3]
    }

    fn has_socket(&self) -> bool {
        self.sockets
            .as_ref()
            .is_some_and(LocalSocketCalls::has_socket)
    }
}
