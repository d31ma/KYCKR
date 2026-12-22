use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{Mutex as FairLock, OwnedMutexGuard};

#[derive(Debug, Default)]
pub(crate) struct NamedLocks {
    locks: Mutex<HashMap<String, Arc<FairLock<()>>>>,
}

impl NamedLocks {
    const MAX_NAMES: usize = 4096;

    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub(super) async fn hold(&self, name: &str) -> Option<OwnedMutexGuard<()>> {
        let lock = self.lock_for(name)?;
        Some(lock.lock_owned().await)
    }

    pub(super) fn forget_unused(&self, name: &str) {
        let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
        let unused = locks
            .get(name)
            .is_some_and(|lock| Arc::strong_count(lock) == 1);
        if unused {
            locks.remove(name);
        }
    }

    fn lock_for(&self, name: &str) -> Option<Arc<FairLock<()>>> {
        let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
        let full = locks.len() >= Self::MAX_NAMES && !locks.contains_key(name);
        if full {
            return None;
        }
        let lock = locks.entry(name.to_owned()).or_default();
        Some(Arc::clone(lock))
    }
}
