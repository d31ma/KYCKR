use super::life_view::LifeView;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::watch;
use yckr_contracts::ProductState;

pub struct BackendLife {
    view: watch::Sender<LifeView>,
    last_call: Mutex<Option<Instant>>,
    address: Mutex<Option<String>>,
}

impl BackendLife {
    pub const LINKED: &'static str = "frontend linked";
    pub const GONE: &'static str = "frontend gone";

    #[must_use]
    pub fn new() -> Self {
        let (view, _receiver) = watch::channel(LifeView::now(ProductState::Starting, None));
        Self {
            view,
            last_call: Mutex::new(None),
            address: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<LifeView> {
        self.view.subscribe()
    }

    #[must_use]
    pub fn view(&self) -> LifeView {
        self.view.borrow().clone()
    }

    #[must_use]
    pub fn address(&self) -> Option<String> {
        self.address.lock().ok().and_then(|address| address.clone())
    }

    #[must_use]
    pub fn ready_at(&self, address: SocketAddr) -> bool {
        let _noted = self
            .address
            .lock()
            .map(|mut known| *known = Some(address.to_string()));
        self.view.send_if_modified(Self::become_ready)
    }

    fn become_ready(view: &mut LifeView) -> bool {
        if view.state == ProductState::Stopping {
            return false;
        }
        *view = LifeView::now(ProductState::Ready, None);
        true
    }

    pub fn enter(&self, state: ProductState) {
        let _previous = self.view.send_replace(LifeView::now(state, None));
    }

    pub fn frontend_called(&self) {
        self.note_call();
        let _changed = self.view.send_if_modified(Self::link);
    }

    pub fn forget_quiet_frontend(&self, quiet: Duration) {
        let idle = self.quiet_longer_than(quiet);
        let _changed = self.view.send_if_modified(|view| Self::unlink(view, idle));
    }

    fn note_call(&self) {
        let _noted = self
            .last_call
            .lock()
            .map(|mut last| *last = Some(Instant::now()));
    }

    fn quiet_longer_than(&self, quiet: Duration) -> bool {
        self.last_call
            .lock()
            .ok()
            .and_then(|last| *last)
            .is_some_and(|called| called.elapsed() > quiet)
    }

    fn link(view: &mut LifeView) -> bool {
        if view.state != ProductState::Ready {
            return false;
        }
        *view = LifeView::now(ProductState::Serving, Some(Self::LINKED));
        true
    }

    fn unlink(view: &mut LifeView, idle: bool) -> bool {
        if [view.state == ProductState::Serving, idle] != [true, true] {
            return false;
        }
        *view = LifeView::now(ProductState::Ready, Some(Self::GONE));
        true
    }
}

impl Default for BackendLife {
    fn default() -> Self {
        Self::new()
    }
}
