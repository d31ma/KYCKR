use super::named_locks::NamedLocks;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;

#[derive(Clone)]
pub(super) struct HeldLocks {
    shared: Arc<NamedLocks>,
    held: Arc<Mutex<HashMap<String, OwnedMutexGuard<()>>>>,
}

impl HeldLocks {
    const MAX_NAME_BYTES: usize = 128;
    const MAX_HELD: usize = 16;
    const NO_WAIT_LIMIT: Duration = Duration::from_hours(1);
    const HOLD: &str = "hold";
    const RELEASE: &str = "release";

    pub(super) fn new(shared: Arc<NamedLocks>) -> Self {
        Self {
            shared,
            held: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub(super) async fn answer(&self, command: &Value) -> Option<Value> {
        let name = Self::name(command)?;
        let action = command.get("action").and_then(Value::as_str)?;
        let held = self.act(action, name, Self::wait(command)).await?;
        Some(json!({ "held": held }))
    }

    async fn act(&self, action: &str, name: &str, wait: Duration) -> Option<bool> {
        match action {
            Self::HOLD => self.hold(name, wait).await,
            Self::RELEASE => Some(self.release(name)),
            _ => None,
        }
    }

    async fn hold(&self, name: &str, wait: Duration) -> Option<bool> {
        let holds = self.holds(name)?;
        let wait = wait * u32::from(!holds);
        let guard = self.guard_within(name, wait).await?;
        Some(self.keep(name, guard) | holds)
    }

    async fn guard_within(
        &self,
        name: &str,
        wait: Duration,
    ) -> Option<Option<OwnedMutexGuard<()>>> {
        tokio::time::timeout(wait, self.shared.hold(name))
            .await
            .map_or(Some(None), |guard| guard.map(Some))
    }

    fn holds(&self, name: &str) -> Option<bool> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let room = held.len() < Self::MAX_HELD;
        let holds = held.contains_key(name);
        [holds, room].contains(&true).then_some(holds)
    }

    fn keep(&self, name: &str, guard: Option<OwnedMutexGuard<()>>) -> bool {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        guard
            .map(|guard| held.insert(name.to_owned(), guard))
            .is_some()
    }

    fn release(&self, name: &str) -> bool {
        let guard = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(name);
        drop(guard);
        self.shared.forget_unused(name);
        false
    }

    fn name(command: &Value) -> Option<&str> {
        let name = command.get("name").and_then(Value::as_str)?;
        let fits = (1..=Self::MAX_NAME_BYTES).contains(&name.len());
        fits.then_some(name)
    }

    fn wait(command: &Value) -> Duration {
        command
            .get("waitMs")
            .and_then(Value::as_u64)
            .map_or(Self::NO_WAIT_LIMIT, Duration::from_millis)
    }
}

impl Drop for HeldLocks {
    fn drop(&mut self) {
        let last = Arc::strong_count(&self.held) == 1;
        let names = Self::names_when(last, &self.held);
        self.release_all(names);
    }
}

impl HeldLocks {
    fn release_all(&self, names: Vec<String>) {
        for name in names {
            self.release(&name);
        }
    }

    fn names_when(last: bool, held: &Mutex<HashMap<String, OwnedMutexGuard<()>>>) -> Vec<String> {
        if !last {
            return Vec::new();
        }
        let held = held.lock().unwrap_or_else(PoisonError::into_inner);
        held.keys().cloned().collect()
    }
}
