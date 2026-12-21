use crate::handler::{HandlerSupervisor, TopicDeliveries};
use std::sync::Arc;

pub(in crate::server) struct BackgroundPlan {
    pub(in crate::server) supervisor: Arc<HandlerSupervisor>,
    pub(in crate::server) workers: Vec<(
        crate::project::ScheduledWorker,
        crate::handler::HandlerSource,
    )>,
    pub(in crate::server) topics: TopicDeliveries,
    pub(in crate::server) jobs: Option<crate::server::JobRunner>,
}
