use super::{BodyFrameFields, BodyLength, ProcessFailure};
use crate::Failure;
use base64::Engine as _;
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerResponse};

pub(super) struct BodyFrame;

impl BodyFrame {
    pub(super) const MAX_PIECE_BYTES: usize = 256 * 1024;
    const HEAD: &'static str = "head";
    const PIECE: &'static str = "piece";
    const END: &'static str = "end";
    const PROTOCOL_VERSION: u8 = 2;
    const CONTENT_TYPE: &'static str = "content-type";
    const OCTET_STREAM: &'static str = "application/octet-stream";

    pub(super) fn head(frame: &[u8], request_id: &str) -> Option<Result<HandlerResponse, Failure>> {
        let fields = serde_json::from_slice::<BodyFrameFields>(frame).ok();
        let head = fields.filter(|fields| fields.kind == Self::HEAD)?;
        Some(Self::owned(head, request_id).map(Self::response))
    }

    pub(super) fn piece(frame: &[u8], request_id: &str) -> Result<Option<Vec<u8>>, Failure> {
        let fields = serde_json::from_slice::<BodyFrameFields>(frame)
            .map_err(|_| ProcessFailure::stream("A body piece is not a valid frame."))?;
        let fields = Self::owned(fields, request_id)?;
        let fields = Self::without_error(fields)?;
        Self::bytes_or_end(fields)
    }

    fn owned(fields: BodyFrameFields, request_id: &str) -> Result<BodyFrameFields, Failure> {
        let owner = [
            fields.protocol_version == Self::PROTOCOL_VERSION,
            fields.request_id == request_id,
        ];
        if owner != [true, true] {
            return Err(ProcessFailure::stream(
                "A body frame violates Handler Protocol v2.",
            ));
        }
        Ok(fields)
    }

    fn without_error(fields: BodyFrameFields) -> Result<BodyFrameFields, Failure> {
        if fields.error.as_ref().is_some_and(|error| !error.is_null()) {
            return Err(ProcessFailure::stream(
                "The handler ended its body with an error.",
            ));
        }
        Ok(fields)
    }

    fn bytes_or_end(fields: BodyFrameFields) -> Result<Option<Vec<u8>>, Failure> {
        if fields.kind == Self::END {
            return Ok(None);
        }
        Self::piece_bytes(fields).map(Some)
    }

    fn piece_bytes(fields: BodyFrameFields) -> Result<Vec<u8>, Failure> {
        let body = fields
            .body
            .filter(|_| fields.kind == Self::PIECE)
            .filter(|body| body.encoding == HandlerBodyEncoding::Base64)
            .ok_or_else(|| ProcessFailure::stream("A body piece has an invalid envelope."))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(body.data)
            .map_err(|_| ProcessFailure::stream("A body piece is not valid base64."))?;
        Self::check_size(bytes)
    }

    fn check_size(bytes: Vec<u8>) -> Result<Vec<u8>, Failure> {
        if bytes.len() > Self::MAX_PIECE_BYTES {
            return Err(ProcessFailure::stream(
                "A body piece exceeds the 256 KiB piece limit.",
            ));
        }
        Ok(bytes)
    }

    fn response(head: BodyFrameFields) -> HandlerResponse {
        let empty = HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: String::new(),
        };
        let headers = BodyLength::without_invalid(Self::with_default_type(head.headers));
        HandlerResponse::success(head.request_id, head.status, headers, empty)
    }

    fn with_default_type(mut headers: HandlerHeaders) -> HandlerHeaders {
        let typed = headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case(Self::CONTENT_TYPE));
        if !typed {
            let value = vec![String::from(Self::OCTET_STREAM)];
            headers.insert(String::from(Self::CONTENT_TYPE), value);
        }
        headers
    }
}
