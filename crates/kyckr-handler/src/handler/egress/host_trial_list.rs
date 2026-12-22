use super::RuntimeHostEntry;
use std::sync::{Mutex, PoisonError};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Default)]
pub(super) struct HostTrialList {
    entries: Mutex<Vec<RuntimeHostEntry>>,
    ended: CancellationToken,
}

impl HostTrialList {
    pub(super) fn add(
        &self,
        entry: RuntimeHostEntry,
        accepts: impl Fn(&[RuntimeHostEntry]) -> bool,
    ) -> bool {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let next = Self::with(&entries, entry);
        let accepted = accepts(&next);
        *entries = Self::chosen(accepted, next, &entries);
        accepted
    }

    pub(super) fn entry(&self, host: &str, port: u16) -> Option<RuntimeHostEntry> {
        let key = (RuntimeHostEntry::normal_host(host), port);
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.iter().find(|entry| entry.key() == key).cloned()
    }

    pub(super) fn end(&self) {
        self.ended.cancel();
    }

    pub(super) async fn ended(&self) {
        self.ended.cancelled().await;
    }

    fn with(entries: &[RuntimeHostEntry], added: RuntimeHostEntry) -> Vec<RuntimeHostEntry> {
        let kept = entries.iter().filter(|entry| entry.key() != added.key());
        let mut next = kept.cloned().collect::<Vec<_>>();
        next.push(added);
        next
    }

    fn chosen(
        accepted: bool,
        next: Vec<RuntimeHostEntry>,
        before: &[RuntimeHostEntry],
    ) -> Vec<RuntimeHostEntry> {
        if accepted {
            return next;
        }
        before.to_vec()
    }
}
