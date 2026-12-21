use crate::{Failure, KyckrCode};
use yckr_core::failure::diagnostic;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};

pub(in crate::server) struct UnconnectedMarkers;

impl UnconnectedMarkers {
    const CODE: u16 = 2214;
    const FROM_JOBS: &'static str = "@FromJobs";

    pub(in crate::server) fn check<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
    ) -> Result<(), Failure> {
        routes.into_iter().try_for_each(Self::check_route)
    }

    fn check_route(route: &Route) -> Result<(), Failure> {
        if route.parameters.iter().any(Self::is_jobs) {
            return Err(Self::refusal(route));
        }
        Ok(())
    }

    fn is_jobs(parameter: &RouteParameter) -> bool {
        parameter.source == ParameterSource::Jobs
    }

    fn refusal(route: &Route) -> Failure {
        let subject = format!("The route method '{}'", route.method);
        let marker = Self::FROM_JOBS;
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!("{subject} uses {marker}, which this server does not serve yet."),
            Some(format!(
                "Remove {marker} from {subject} until a KYCKR release serves it."
            )),
            None,
        ))
    }
}
