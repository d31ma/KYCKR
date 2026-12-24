use super::JobRunner;
use super::job_listing::JobListing;
use super::server_job::ServerJob;
use super::server_jobs::ServerJobs;
use crate::handler::{HandlerSupervisor, PreparedProject};
use crate::{ApplicationConfig, Failure, KyckrCode, YonIsolationPolicy};
use kyckr_jobs::records::{JobFolder, JobLimits, JobQueue};
use kyckr_jobs::settings::{JobListSettings, JobRestartSettings, JobSettings};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use yckr_core::failure::diagnostic;
use yckr_core::outgoing_hosts_rule::OutgoingHostsRule;
use yckr_core::plan::Route;
use yckr_core::route_access::RouteAccess;
use yckr_source::project::DeclaredJob;

pub(in crate::server) struct JobRoute;

impl JobRoute {
    const CODE: u16 = 2230;
    const STARTS_JOB: &'static str = "@StartsJob";
    const STOPS_JOB: &'static str = "@StopsJob";
    const CLEARS_JOBS: &'static str = "@ClearsJobs";
    const FROM_JOBS: &'static str = "@FromJobs";
    const NO_ROLE: &'static str =
        "needs @SignedIn, or @Allow with a role, so that each job has a known caller";
    const FIRECRACKER: &'static str = "Jobs do not run in Firecracker isolation yet.";

    pub(in crate::server) fn check<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        jobs: &[DeclaredJob],
        application: &ApplicationConfig,
    ) -> Result<(), Failure> {
        let names: HashSet<&str> = jobs.iter().map(DeclaredJob::name).collect();
        routes
            .into_iter()
            .try_for_each(|route| Self::check_route(route, &names))?;
        Self::check_isolation(jobs.first(), application)
    }

    pub(in crate::server) fn runner(
        prepared: &PreparedProject,
        supervisor: &Arc<HandlerSupervisor>,
        root: &Path,
    ) -> Result<Option<JobRunner>, Failure> {
        let jobs = Self::served_jobs(prepared.project().jobs(), supervisor.application());
        Self::runner_for(jobs, prepared, supervisor, root)
    }

    fn check_route(route: &Route, names: &HashSet<&str>) -> Result<(), Failure> {
        Self::marked(route).map_or(Ok(()), |(marker, job)| {
            Self::check_marked(route, marker, job, names)
        })
    }

    fn marked(route: &Route) -> Option<(&'static str, &str)> {
        let starts = route
            .starts_job
            .as_deref()
            .map(|job| (Self::STARTS_JOB, job));
        let stops = || route.stops_job.as_deref().map(|job| (Self::STOPS_JOB, job));
        let clears = || {
            route
                .clears_jobs
                .as_deref()
                .map(|job| (Self::CLEARS_JOBS, job))
        };
        let lists = || JobListing::listed_job(route).map(|job| (Self::FROM_JOBS, job));
        starts.or_else(stops).or_else(clears).or_else(lists)
    }

    fn check_marked(
        route: &Route,
        marker: &str,
        job: &str,
        names: &HashSet<&str>,
    ) -> Result<(), Failure> {
        Self::has_a_known_caller(&route.access)
            .then_some(())
            .ok_or_else(|| Self::route_failure(route, marker, Self::NO_ROLE))?;
        let reason = format!(
            "names the job {job:?}, but no class in server/workers has @Job with that name"
        );
        names
            .contains(job)
            .then_some(())
            .ok_or_else(|| Self::route_failure(route, marker, &reason))
    }

    fn has_a_known_caller(access: &RouteAccess) -> bool {
        [
            access == &RouteAccess::SignedIn,
            OutgoingHostsRule::may_change(access),
        ]
        .contains(&true)
    }

    fn check_isolation(
        first: Option<&DeclaredJob>,
        application: &ApplicationConfig,
    ) -> Result<(), Failure> {
        first.map_or(Ok(()), |job| Self::refuse_firecracker(job, application))
    }

    fn refuse_firecracker(
        job: &DeclaredJob,
        application: &ApplicationConfig,
    ) -> Result<(), Failure> {
        let message = format!("The job worker '{}': {}", job.relative(), Self::FIRECRACKER);
        Self::firecracker(application)?
            .then(|| Self::failure(message))
            .map_or(Ok(()), Err)
    }

    fn firecracker(application: &ApplicationConfig) -> Result<bool, Failure> {
        let policy = YonIsolationPolicy::from_application(application)?;
        Ok(matches!(policy, YonIsolationPolicy::Firecracker(_)))
    }

    fn served_jobs<'a>(
        jobs: &'a [DeclaredJob],
        application: &ApplicationConfig,
    ) -> &'a [DeclaredJob] {
        if application.runs_scheduled_workers() {
            return jobs;
        }
        eprintln!(
            "Jobs are off (yon.server.workers is false): {} @Job worker(s) will not run.",
            jobs.len()
        );
        &[]
    }

    fn runner_for(
        jobs: &[DeclaredJob],
        prepared: &PreparedProject,
        supervisor: &Arc<HandlerSupervisor>,
        root: &Path,
    ) -> Result<Option<JobRunner>, Failure> {
        if jobs.is_empty() {
            return Ok(None);
        }
        let document = Self::document(supervisor.application());
        let settings = JobSettings::from_document(&document)?;
        let lists = JobListSettings::from_document(&document)?;
        let server_jobs = ServerJobs::new(
            Self::started_with_server(jobs),
            JobRestartSettings::from_document(&document)?,
        );
        let queue = JobQueue::open(JobFolder::open(root, &settings)?, settings.keep)?;
        let entries = jobs.iter().map(|job| Self::entry(job, prepared)).collect();
        Ok(Some(JobRunner::new(
            queue,
            (lists, server_jobs),
            entries,
            supervisor,
        )))
    }

    fn started_with_server(jobs: &[DeclaredJob]) -> HashMap<String, ServerJob> {
        jobs.iter()
            .filter_map(|job| Some((job.name().to_owned(), ServerJob::of(job)?)))
            .collect()
    }

    fn entry(
        job: &DeclaredJob,
        prepared: &PreparedProject,
    ) -> (
        String,
        (
            JobLimits,
            crate::handler::HandlerSource,
            String,
            Option<String>,
        ),
    ) {
        let declared = job.job();
        let limits = JobLimits {
            most_seconds: declared.most_seconds,
            most_at_once: declared.most_at_once,
            most_waiting: declared.most_waiting,
            restart: declared.restart,
        };
        let source = prepared.source(job.source()).clone();
        (
            job.name().to_owned(),
            (
                limits,
                source,
                job.relative().to_owned(),
                job.input().map(str::to_owned),
            ),
        )
    }

    fn document(application: &ApplicationConfig) -> Value {
        application
            .handler_json()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    }

    fn route_failure(route: &Route, marker: &str, reason: &str) -> Failure {
        Self::failure(format!(
            "The route method '{}' uses {marker}, which {reason}.",
            route.method
        ))
    }

    fn failure(message: String) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            message,
            Some(String::from(
                "Mark the route with @SignedIn, or with @Allow and a role, and name a job of server/workers that has @Job.",
            )),
            None,
        ))
    }
}
