use super::WarmStop;
use super::body_frame::BodyFrame;
use crate::Failure;
use yckr_contracts::HandlerResponse;

pub(super) enum WarmReply {
    Whole(Vec<u8>),
    Head(HandlerResponse),
    Stopped(WarmStop),
}

impl WarmReply {
    pub(super) fn sort(reply: Result<Vec<u8>, WarmStop>, request_id: &str) -> Self {
        reply.map_or_else(Self::Stopped, |frame| Self::from_frame(frame, request_id))
    }

    fn from_frame(frame: Vec<u8>, request_id: &str) -> Self {
        match BodyFrame::head(&frame, request_id) {
            None => Self::Whole(frame),
            Some(head) => Self::from_head(head),
        }
    }

    fn from_head(head: Result<HandlerResponse, Failure>) -> Self {
        head.map_or_else(
            |failure| Self::Stopped(WarmStop::Broken(failure)),
            Self::Head,
        )
    }
}
