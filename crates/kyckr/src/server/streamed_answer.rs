use super::ServerResponse;
use crate::handler::StreamedBodies;
use axum::body::Body;
use axum::http::Response;
use yckr_contracts::HandlerResponse;

pub(in crate::server) struct StreamedAnswer;

impl StreamedAnswer {
    pub(in crate::server) fn from_handler(response: HandlerResponse) -> Response<Body> {
        let body = StreamedBodies::claim(&response.request_id);
        Self::whole_or_streamed(response, body)
    }

    pub(in crate::server) fn from_head_handler(response: HandlerResponse) -> Response<Body> {
        drop(StreamedBodies::claim(&response.request_id));
        ServerResponse::from_head_handler(response)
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
