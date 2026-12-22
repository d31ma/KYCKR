use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::Instant;
use yckr_contracts::HandlerRequest;

#[derive(Clone, Copy)]
pub(super) struct CallPlace<'a> {
    pub(super) permits: &'a Arc<Semaphore>,
    pub(super) longest: Duration,
}

impl CallPlace<'_> {
    pub(super) fn deadline(&self, request: &HandlerRequest) -> Instant {
        let requested = request
            .deadline_ms
            .map_or(self.longest, Duration::from_millis);
        Instant::now() + requested.min(self.longest)
    }
}
