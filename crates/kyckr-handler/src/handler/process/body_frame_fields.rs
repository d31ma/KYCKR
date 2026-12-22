use serde::Deserialize;
use serde_json::Value;
use yckr_contracts::{HandlerBody, HandlerHeaders};

#[derive(Deserialize)]
pub(super) struct BodyFrameFields {
    pub(super) protocol_version: u8,
    pub(super) request_id: String,
    pub(super) kind: String,
    #[serde(default)]
    pub(super) status: u16,
    #[serde(default)]
    pub(super) headers: HandlerHeaders,
    #[serde(default)]
    pub(super) body: Option<HandlerBody>,
    #[serde(default)]
    pub(super) error: Option<Value>,
}
