use std::time::Instant;
use yckr_contracts::ProductState;

#[derive(Clone, Debug)]
pub struct LifeView {
    pub state: ProductState,
    pub since: Instant,
    pub detail: Option<String>,
}

impl LifeView {
    #[must_use]
    pub fn now(state: ProductState, detail: Option<&str>) -> Self {
        Self {
            state,
            since: Instant::now(),
            detail: detail.map(str::to_owned),
        }
    }
}
