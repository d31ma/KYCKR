use super::ServerResponse;
use crate::handler::StreamedBodies;
use axum::body::Body;
use axum::http::Response;
use yckr_contracts::HandlerResponse;

pub(in crate::server) struct StreamedAnswer;

impl StreamedAnswer {
    pub(in crate::server) fn from_handler(response: HandlerResponse) -> Response<Body> {
        let body = StreamedBodies::claim(&response.request_id);
        let answer = ServerResponse::from_handler(response);
        Self::with_body(answer, body)
    }

    pub(in crate::server) fn from_head_handler(response: HandlerResponse) -> Response<Body> {
        drop(StreamedBodies::claim(&response.request_id));
        ServerResponse::from_head_handler(response)
    }

    fn with_body(answer: Response<Body>, body: Option<Body>) -> Response<Body> {
        match body {
            None => answer,
            Some(body) => Response::from_parts(answer.into_parts().0, body),
        }
    }
}
