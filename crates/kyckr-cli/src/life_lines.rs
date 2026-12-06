use kyckr::{BackendLife, LifeView};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch::Receiver;
use tokio::task::JoinHandle;
use yckr_serve::status_route::StatusRoute;

pub struct LifeLines;

impl LifeLines {
    const MISSED_POLLS: u64 = 3;
    const CHECK_EVERY: Duration = Duration::from_secs(1);

    #[must_use]
    pub fn watch(life: Arc<BackendLife>) -> JoinHandle<()> {
        tokio::spawn(Self::run(life))
    }

    async fn run(life: Arc<BackendLife>) {
        let mut changes = life.subscribe();
        let mut ticks = tokio::time::interval(Self::CHECK_EVERY);
        loop {
            tokio::select! {
                _tick = ticks.tick() => life.forget_quiet_frontend(Self::quiet()),
                update = changes.changed() => Self::print(update.is_ok(), &mut changes),
            }
        }
    }

    fn quiet() -> Duration {
        Duration::from_millis(StatusRoute::POLL_INTERVAL_MS * Self::MISSED_POLLS)
    }

    fn print(alive: bool, changes: &mut Receiver<LifeView>) {
        let detail = changes.borrow_and_update().detail.clone();
        let line = detail.filter(|_| alive);
        if let Some(text) = line {
            eprintln!("yckr: {text}");
        }
    }
}
