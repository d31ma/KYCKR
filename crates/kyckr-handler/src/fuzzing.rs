use crate::Failure;
use std::path::Path;
use yckr_contracts::HandlerResponse;

pub fn decode_response_frame(bytes: &[u8], request_id: &str) -> Result<HandlerResponse, Failure> {
    crate::handler::frame::HandlerFrame::response(bytes, request_id)
}

pub fn managed_resource_headers(bytes: &[u8]) {
    crate::handler::fuzz_resource_headers(bytes);
}

pub fn compile_backend_annotations(source: &str, extension: &str) -> Result<(), Failure> {
    let path = format!("server/controllers/FuzzController.{extension}");
    let path = Path::new(&path);
    crate::behavior::gateway_declarations(path, source)?;
    crate::yon::lower_with_routes(path, source, None).map(|_| ())
}

pub fn application_configuration(bytes: &[u8]) {
    yckr_source::application::fuzz(bytes);
}
