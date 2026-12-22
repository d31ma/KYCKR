use super::JobRunner;
use super::job_caller::JobCaller;
use kyckr_jobs::records::JobRecord;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};

pub(in crate::server) struct JobListing;

impl JobListing {
    const PROGRESS: &'static str = "progress";
    const OWNER: &'static str = "owner";
    const TITLE: &'static str = "title";
    const ERROR: &'static str = "error";

    pub(in crate::server) fn for_route(
        runner: Option<&JobRunner>,
        route: &Route,
        identity: Option<&Value>,
    ) -> BTreeMap<String, Value> {
        Self::named_lists(runner, route, JobCaller::new(route, identity))
    }

    pub(in crate::server) fn listed_job(route: &Route) -> Option<&str> {
        Self::first_jobs_parameter(route).map(|parameter| parameter.name.as_str())
    }

    pub(in crate::server) fn route_entry(record: &JobRecord) -> Value {
        let entry = json!({
            "id": record.id,
            "state": record.state.text(),
            "started": record.started,
            "ended": record.ended,
        });
        Self::with_texts(entry, record)
    }

    pub(in crate::server) fn operator_entry(record: &JobRecord) -> Value {
        let entry = json!({
            "id": record.id,
            "job": record.job,
            "state": record.state.text(),
            "created": record.created,
            "started": record.started,
            "ended": record.ended,
        });
        let entry = Self::with_text(entry, Self::OWNER, record.owner.as_deref());
        Self::with_texts(entry, record)
    }

    fn with_texts(entry: Value, record: &JobRecord) -> Value {
        let entry = Self::with_text(entry, Self::TITLE, record.title.as_deref());
        let entry = Self::with_text(entry, Self::ERROR, record.error.as_deref());
        Self::with_progress(entry, record)
    }

    fn with_text(mut entry: Value, name: &str, text: Option<&str>) -> Value {
        if let (Some(fields), Some(text)) = (entry.as_object_mut(), text) {
            fields.insert(name.to_owned(), Value::from(text));
        }
        entry
    }

    fn with_progress(mut entry: Value, record: &JobRecord) -> Value {
        if let (Some(fields), Some(progress)) = (entry.as_object_mut(), &record.progress) {
            fields.insert(String::from(Self::PROGRESS), progress.to_value());
        }
        entry
    }

    fn named_lists(
        runner: Option<&JobRunner>,
        route: &Route,
        caller: JobCaller<'_>,
    ) -> BTreeMap<String, Value> {
        route
            .parameters
            .iter()
            .filter(|parameter| Self::is_jobs(parameter))
            .map(|parameter| {
                (
                    parameter.name.clone(),
                    Self::listed(runner, &parameter.name, caller),
                )
            })
            .collect()
    }

    fn first_jobs_parameter(route: &Route) -> Option<&RouteParameter> {
        route
            .parameters
            .iter()
            .find(|parameter| Self::is_jobs(parameter))
    }

    fn is_jobs(parameter: &RouteParameter) -> bool {
        parameter.source == ParameterSource::Jobs
    }

    fn listed(runner: Option<&JobRunner>, job: &str, caller: JobCaller<'_>) -> Value {
        runner.map_or_else(
            || Value::Array(Vec::new()),
            |runner| runner.listing(job, caller),
        )
    }
}
