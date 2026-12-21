use crate::{Failure, KyckrCode};
use yckr_core::failure::diagnostic;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_source::project::DeclaredJob;

pub(in crate::server) struct UnconnectedMarkers;

impl UnconnectedMarkers {
    const CODE: u16 = 2214;
    const CHANGES_OUTGOING_HOSTS: &'static str = "@ChangesOutgoingHosts";
    const STARTS_JOB: &'static str = "@StartsJob";
    const STOPS_JOB: &'static str = "@StopsJob";
    const FROM_JOBS: &'static str = "@FromJobs";
    const JOB: &'static str = "@Job";

    pub(in crate::server) fn check<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        jobs: &[DeclaredJob],
    ) -> Result<(), Failure> {
        routes.into_iter().try_for_each(Self::check_route)?;
        Self::check_jobs(jobs)
    }

    fn check_jobs(jobs: &[DeclaredJob]) -> Result<(), Failure> {
        jobs.first()
            .map_or(Ok(()), |job| Err(Self::job_refusal(job)))
    }

    fn check_route(route: &Route) -> Result<(), Failure> {
        Self::marker(route).map_or(Ok(()), |marker| Err(Self::route_refusal(route, marker)))
    }

    fn marker(route: &Route) -> Option<&'static str> {
        [
            route
                .changes_outgoing_hosts
                .as_ref()
                .map(|_| Self::CHANGES_OUTGOING_HOSTS),
            route.starts_job.as_ref().map(|_| Self::STARTS_JOB),
            route.stops_job.as_ref().map(|_| Self::STOPS_JOB),
            Self::jobs_parameter(route),
        ]
        .into_iter()
        .flatten()
        .next()
    }

    fn jobs_parameter(route: &Route) -> Option<&'static str> {
        route
            .parameters
            .iter()
            .any(Self::is_jobs)
            .then_some(Self::FROM_JOBS)
    }

    fn is_jobs(parameter: &RouteParameter) -> bool {
        parameter.source == ParameterSource::Jobs
    }

    fn route_refusal(route: &Route, marker: &str) -> Failure {
        Self::refusal(format!("The route method '{}'", route.method), marker)
    }

    fn job_refusal(job: &DeclaredJob) -> Failure {
        Self::refusal(format!("The job worker '{}'", job.relative()), Self::JOB)
    }

    fn refusal(subject: String, marker: &str) -> Failure {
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
