use crate::handler::HandlerSource;
use crate::project::RouteNode;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(in crate::server) struct DispatchRoute {
    pub(in crate::server) route: String,
    pub(in crate::server) handler: HandlerSource,
    pub(in crate::server) mapping: Arc<yckr_core::plan::Route>,
}

impl DispatchRoute {
    pub(in crate::server) fn discover(prepared: &crate::handler::PreparedProject) -> Vec<Self> {
        let project = prepared.project();
        project
            .route_graph()
            .routes()
            .iter()
            .flat_map(|route| Self::from_route_node(prepared, route))
            .collect()
    }

    fn from_route_node(prepared: &crate::handler::PreparedProject, route: &RouteNode) -> Vec<Self> {
        route
            .handlers()
            .iter()
            .flat_map(|handler| Self::mapped(route.route(), prepared.source(handler.source())))
            .collect()
    }

    fn mapped(pattern: &str, handler: &HandlerSource) -> Vec<Self> {
        handler
            .routes()
            .iter()
            .filter(|mapping| mapping.pattern.as_deref() == Some(pattern))
            .map(|mapping| Self {
                route: String::from(pattern),
                handler: handler.clone(),
                mapping: Arc::new(mapping.clone()),
            })
            .collect()
    }
}
