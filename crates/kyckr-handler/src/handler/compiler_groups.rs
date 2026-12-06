use command_group::GroupChild;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

pub struct CompilerGroups {
    running: Mutex<BTreeMap<u64, Arc<Mutex<GroupChild>>>>,
    next_key: AtomicU64,
    ended: AtomicBool,
}

impl CompilerGroups {
    pub fn end_all() {
        let groups = Self::shared();
        groups.ended.store(true, Ordering::SeqCst);
        let running = groups.running_map();
        Self::kill_each(&running);
    }

    pub(crate) fn enter(child: GroupChild) -> (u64, Arc<Mutex<GroupChild>>) {
        let groups = Self::shared();
        let shared = Arc::new(Mutex::new(child));
        let key = groups.next_key.fetch_add(1, Ordering::SeqCst);
        let mut running = groups.running_map();
        running.insert(key, Arc::clone(&shared));
        Self::kill_when(groups.ended.load(Ordering::SeqCst), &shared);
        (key, shared)
    }

    pub(crate) fn leave(key: u64) {
        let _removed = Self::shared().running_map().remove(&key);
    }

    pub(crate) fn locked(child: &Mutex<GroupChild>) -> MutexGuard<'_, GroupChild> {
        child.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn shared() -> &'static Self {
        static SHARED: OnceLock<CompilerGroups> = OnceLock::new();
        SHARED.get_or_init(Self::new)
    }

    fn new() -> Self {
        Self {
            running: Mutex::new(BTreeMap::new()),
            next_key: AtomicU64::new(0),
            ended: AtomicBool::new(false),
        }
    }

    fn running_map(&self) -> MutexGuard<'_, BTreeMap<u64, Arc<Mutex<GroupChild>>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn kill_each(running: &BTreeMap<u64, Arc<Mutex<GroupChild>>>) {
        for child in running.values() {
            let _killed = Self::locked(child).kill();
        }
    }

    fn kill_when(ended: bool, child: &Mutex<GroupChild>) {
        if ended {
            let _killed = Self::locked(child).kill();
        }
    }
}
