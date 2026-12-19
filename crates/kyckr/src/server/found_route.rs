use super::controller_dispatch::Rejection;
use std::collections::BTreeMap;
use yckr_core::routing::{RestRefusal, RouteMatch};

pub(in crate::server) struct FoundRoute {
    pub(in crate::server) matched: RouteMatch,
    pub(in crate::server) refusal: Option<RestRefusal>,
}

impl FoundRoute {
    const PATH_PART: &'static str = "path";

    pub(in crate::server) fn find<'a>(
        patterns: impl IntoIterator<Item = &'a str>,
        path: &str,
    ) -> Option<Self> {
        RouteMatch::find(patterns, path).map(Self::from_result)
    }

    fn from_result(found: Result<RouteMatch, RestRefusal>) -> Self {
        match found {
            Ok(matched) => Self {
                matched,
                refusal: None,
            },
            Err(refusal) => Self {
                matched: RouteMatch {
                    route: refusal.route.clone(),
                    parameters: BTreeMap::new(),
                },
                refusal: Some(refusal),
            },
        }
    }

    pub(in crate::server) fn check(refusal: Option<&RestRefusal>) -> Result<(), Rejection> {
        refusal.map_or(Ok(()), |refusal| {
            Err(Rejection::new(
                Self::PATH_PART,
                &refusal.parameter,
                &refusal.message(),
            ))
        })
    }
}
