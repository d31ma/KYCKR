use super::{HandlerCallLabel, HandlerSupervisor, WarmStop};
use crate::handler::frame::{FramePrefix, HandlerFrame};
use crate::handler::topic_bus::TopicOutbox;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use yckr_contracts::HandlerRequest;

pub(super) struct WarmContext {
    pub(super) label: HandlerCallLabel,
    pub(super) direct: bool,
    pub(super) topics: Option<Arc<TopicOutbox>>,
    pub(super) deadline: Instant,
    pub(super) grace: Duration,
}

impl WarmContext {
    pub(super) fn request_frame(
        &self,
        request: &HandlerRequest,
        style: FramePrefix,
    ) -> Result<Vec<u8>, WarmStop> {
        let timed = HandlerSupervisor::timed_request(request, self.deadline, self.grace);
        let frame = timed.and_then(|timed| HandlerFrame::request(&timed));
        frame
            .map(|frame| style.reframed(&frame))
            .map_err(WarmStop::Broken)
    }
}
