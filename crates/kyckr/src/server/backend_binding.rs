use super::OperatorFloors;
use super::backend_life::BackendLife;
use super::server_kind::ServerKind;
use std::sync::Arc;

pub struct BackendBinding {
    pub kind: ServerKind,
    pub application: crate::ApplicationConfig,
    pub secret: String,
    pub port: u16,
    pub life: Arc<BackendLife>,
    pub floors: OperatorFloors,
}
