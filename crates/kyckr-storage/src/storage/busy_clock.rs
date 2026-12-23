use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

pub struct BusyClock {
    spent: Mutex<Duration>,
    running: Mutex<usize>,
    running_since: Mutex<Instant>,
}

impl BusyClock {
    #[must_use]
    pub fn new() -> Self {
        Self {
            spent: Mutex::new(Duration::ZERO),
            running: Mutex::new(0),
            running_since: Mutex::new(Instant::now()),
        }
    }

    pub fn begin(&self) {
        let mut running = Self::locked(&self.running);
        self.start_when_idle(*running);
        *running += 1;
    }

    pub fn end(&self) {
        let mut running = Self::locked(&self.running);
        *running = running.saturating_sub(1);
        self.stop_when_idle(*running);
    }

    pub fn spent_now(&self) -> Duration {
        let running = *Self::locked(&self.running);
        let open = [Duration::ZERO, Self::locked(&self.running_since).elapsed()];
        *Self::locked(&self.spent) + open[usize::from(running > 0)]
    }

    pub(crate) fn is_running(&self) -> bool {
        *Self::locked(&self.running) > 0
    }

    fn start_when_idle(&self, running: usize) {
        if running == 0 {
            *Self::locked(&self.running_since) = Instant::now();
        }
    }

    fn stop_when_idle(&self, running: usize) {
        if running == 0 {
            *Self::locked(&self.spent) += Self::locked(&self.running_since).elapsed();
        }
    }

    fn locked<Value>(value: &Mutex<Value>) -> MutexGuard<'_, Value> {
        value.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for BusyClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::BusyClock;

    #[tokio::test(start_paused = true)]
    async fn time_counts_only_while_something_runs() {
        let clock = BusyClock::new();
        tokio::time::advance(Duration::from_millis(30)).await;
        assert_eq!(clock.spent_now(), Duration::ZERO);
        clock.begin();
        tokio::time::advance(Duration::from_millis(30)).await;
        assert!(clock.is_running());
        assert_eq!(clock.spent_now(), Duration::from_millis(30));
        clock.end();
        let after = clock.spent_now();
        tokio::time::advance(Duration::from_millis(30)).await;
        assert_eq!(clock.spent_now(), after);
        assert!(!clock.is_running());
    }

    #[tokio::test(start_paused = true)]
    async fn overlapping_spans_count_once() {
        let clock = BusyClock::new();
        clock.begin();
        clock.begin();
        tokio::time::advance(Duration::from_millis(300)).await;
        clock.end();
        assert!(clock.is_running());
        clock.end();
        assert_eq!(clock.spent_now(), Duration::from_millis(300));
    }
}
