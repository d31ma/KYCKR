use crate::{Failure, KyckrCode};
use yckr_core::failure::diagnostic;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};

pub(in crate::server) struct UnconnectedMarkers;

impl UnconnectedMarkers {
    const CODE: u16 = 2214;
    const HEAD_VERB: &'static str = "HEAD";
    const HEAD_ROUTE: &'static str = "@HeadRoute";
    const FILE_ANSWER: &'static str = "@FileAnswer";
    const FROM_BODY_FILE: &'static str = "@FromBodyFile";

    pub(in crate::server) fn check<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
    ) -> Result<(), Failure> {
        routes.into_iter().try_for_each(Self::check_route)
    }

    fn check_route(route: &Route) -> Result<(), Failure> {
        Self::marker(route).map_or(Ok(()), |marker| Err(Self::refusal(route, marker)))
    }

    fn marker(route: &Route) -> Option<&'static str> {
        Self::head_marker(route)
            .or_else(|| Self::file_answer_marker(route))
            .or_else(|| Self::body_file_marker(route))
    }

    fn head_marker(route: &Route) -> Option<&'static str> {
        (route.verb == Self::HEAD_VERB).then_some(Self::HEAD_ROUTE)
    }

    fn file_answer_marker(route: &Route) -> Option<&'static str> {
        route.file_answer.as_ref().map(|_| Self::FILE_ANSWER)
    }

    fn body_file_marker(route: &Route) -> Option<&'static str> {
        route
            .parameters
            .iter()
            .any(Self::is_body_file)
            .then_some(Self::FROM_BODY_FILE)
    }

    fn is_body_file(parameter: &RouteParameter) -> bool {
        parameter.source == ParameterSource::BodyFile
    }

    fn refusal(route: &Route, marker: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "The route method '{}' uses {marker}, which this server does not serve yet.",
                route.method
            ),
            Some(format!(
                "Remove {marker} from '{}' until a KYCKR release serves it.",
                route.method
            )),
            None,
        ))
    }
}
