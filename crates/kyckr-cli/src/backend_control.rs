use crate::product_info::ProductInfo;
use dyckr_cli::control::ControlSource;
use kyckr::{BackendLife, LifeView};
use std::sync::Arc;
use tokio::sync::watch;
use yckr_contracts::{LauncherLine, ProductEvent, ProductIdentity, ProductStatus};

pub struct BackendControl {
    life: Arc<BackendLife>,
}

impl BackendControl {
    pub const COMMAND: &'static str = "kyckr serve";

    #[must_use]
    pub const fn new(life: Arc<BackendLife>) -> Self {
        Self { life }
    }
}

impl ControlSource for BackendControl {
    type View = LifeView;

    fn identity(&self) -> ProductIdentity {
        ProductInfo::identity()
    }

    fn status(&self) -> ProductStatus {
        ProductInfo::status(&self.life)
    }

    fn changes(&self) -> watch::Receiver<LifeView> {
        self.life.subscribe()
    }

    fn event(&self, view: &LifeView) -> ProductEvent {
        ProductEvent {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            state: view.state,
            address: self.life.address(),
            detail: view.detail.clone(),
        }
    }
}
