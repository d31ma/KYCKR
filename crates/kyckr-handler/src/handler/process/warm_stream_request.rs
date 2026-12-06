use super::{HandlerCancellation, HandlerEvent};
use crate::handler::HandlerSource;
use crate::handler::resources::ResourceAccess;
use tokio::sync::mpsc;
use tokio::time::Instant;
use yckr_contracts::HandlerRequest;

pub(super) struct WarmStreamRequest<'a> {
    pub(super) source: &'a HandlerSource,
    pub(super) request: &'a HandlerRequest,
    pub(super) resource_access: Option<&'a ResourceAccess>,
    pub(super) deadline: Instant,
    pub(super) events: mpsc::Sender<HandlerEvent>,
    pub(super) cancellation: &'a HandlerCancellation,
}
