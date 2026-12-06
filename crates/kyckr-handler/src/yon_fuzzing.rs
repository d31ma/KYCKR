use crate::Failure;
use yckr_contracts::HandlerResponse;

pub fn decode_response_frame(bytes: &[u8], request_id: &str) -> Result<HandlerResponse, Failure> {
    crate::handler::frame::HandlerFrame::response(bytes, request_id)
}

pub fn managed_resource_headers(bytes: &[u8]) {
    crate::handler::fuzz_resource_headers(bytes);
}
