use super::ServerResponse;
use crate::handler::{BodyUse, StreamedBodies};
use axum::body::Body;
use axum::http::Response;
use yckr_contracts::HandlerResponse;

pub(in crate::server) struct StreamedAnswer;

impl StreamedAnswer {
    const SUCCESS: std::ops::Range<u16> = 200..300;

    pub(in crate::server) fn from_handler(response: HandlerResponse) -> Response<Body> {
        let body = StreamedBodies::claim(&response.request_id, BodyUse::Answer);
        Self::whole_or_streamed(response, body)
    }

    pub(in crate::server) fn from_file_handler(response: HandlerResponse) -> Response<Body> {
        Self::path_or_answer(response)
    }

    pub(in crate::server) fn from_head_handler(response: HandlerResponse) -> Response<Body> {
        drop(StreamedBodies::claim(&response.request_id, BodyUse::Answer));
        ServerResponse::from_head_handler(response)
    }

    fn path_or_answer(response: HandlerResponse) -> Response<Body> {
        if !Self::SUCCESS.contains(&response.status) {
            return Self::from_handler(response);
        }
        Self::path(response)
    }

    fn path(response: HandlerResponse) -> Response<Body> {
        let path = StreamedBodies::claim(&response.request_id, BodyUse::FilePath);
        let (head, whole) = ServerResponse::from_handler(response).into_parts();
        Response::from_parts(head, path.unwrap_or(whole))
    }

    fn whole_or_streamed(response: HandlerResponse, body: Option<Body>) -> Response<Body> {
        match body {
            None => ServerResponse::from_handler(response),
            Some(body) => Self::with_body(response, body),
        }
    }

    fn with_body(response: HandlerResponse, body: Body) -> Response<Body> {
        let head = ServerResponse::from_head_handler(response);
        Response::from_parts(head.into_parts().0, body)
    }
}
