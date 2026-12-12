use kyckr::BackendLife;
use std::future::{Future, pending};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;
use yckr_cli::control::{StopReason, StopRequest};
use yckr_cli::shutdown::ShutdownSignals;
use yckr_contracts::ProductState;

pub struct StopWatch {
    seen: watch::Receiver<bool>,
    grace: Arc<OnceLock<Option<Duration>>>,
}

impl StopWatch {
    pub fn start(
        signals: ShutdownSignals,
        stop: StopRequest,
        life: Arc<BackendLife>,
        reason: Arc<OnceLock<StopReason>>,
    ) -> Self {
        let (sender, seen) = watch::channel(false);
        let grace = Arc::new(OnceLock::new());
        let noted = Arc::clone(&grace);
        let _watching = tokio::spawn(async move {
            let asked = Self::stopped(signals, stop, reason).await;
            let _kept = noted.set(asked);
            life.enter(ProductState::Stopping);
            sender.send_replace(true);
            sender.closed().await;
        });
        Self { seen, grace }
    }

    pub fn seen(&self) -> impl Future<Output = ()> + Send + 'static {
        Self::wait_for_stop(self.seen.clone())
    }

    pub fn has_stopped(&self) -> bool {
        *self.seen.borrow()
    }

    pub fn grace(&self) -> impl Future<Output = Option<Duration>> + Send + 'static {
        let seen = self.seen.clone();
        let grace = Arc::clone(&self.grace);
        async move {
            Self::wait_for_stop(seen).await;
            grace.get().copied().flatten()
        }
    }

    async fn wait_for_stop(mut seen: watch::Receiver<bool>) {
        if seen.wait_for(|stopped| *stopped).await.is_err() {
            pending::<()>().await;
        }
    }

    async fn stopped(
        signals: ShutdownSignals,
        stop: StopRequest,
        reason: Arc<OnceLock<StopReason>>,
    ) -> Option<Duration> {
        tokio::select! {
            () = signals.wait() => None,
            asked = stop.asked() => Some(Self::noted(asked, &reason)),
        }
    }

    fn noted(asked: StopReason, reason: &OnceLock<StopReason>) -> Duration {
        let _kept = reason.set(asked);
        asked.grace()
    }
}
