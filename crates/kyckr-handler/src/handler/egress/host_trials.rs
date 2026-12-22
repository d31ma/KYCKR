use super::HostTrialList;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

type OpenTrials = HashMap<[u8; 32], Arc<HostTrialList>>;

#[derive(Debug, Default)]
pub(super) struct HostTrials {
    open: Mutex<OpenTrials>,
}

impl HostTrials {
    pub(super) fn key(credential: &str) -> [u8; 32] {
        Sha256::digest(credential.as_bytes()).into()
    }

    pub(super) fn begin(&self, key: [u8; 32]) -> Arc<HostTrialList> {
        let list = Arc::new(HostTrialList::default());
        self.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&list));
        list
    }

    pub(super) fn find(&self, key: &[u8; 32]) -> Option<Arc<HostTrialList>> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.get(key).cloned()
    }

    pub(super) fn end(&self, key: &[u8; 32]) {
        let ended = self
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
        let _ended = ended.map(|list| list.end());
    }
}
