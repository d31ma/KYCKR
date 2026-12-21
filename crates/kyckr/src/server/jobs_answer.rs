use super::JobRunner;
use super::job_answer::JobAnswer;
use super::job_listing::JobListing;
use crate::Failure;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, Response, StatusCode};
use axum::routing::{get, post};
use kyckr_jobs::records::{JobFailure, JobRecord};
use serde_json::Value;

#[derive(Clone)]
pub(in crate::server) struct JobsAnswer {
    runner: Option<JobRunner>,
}

impl JobsAnswer {
    pub(in crate::server) const LIST_PATH: &'static str = "/.yckr/jobs";
    pub(in crate::server) const STOP_PATH: &'static str = "/.yckr/jobs/stop";
    const JSON: &'static str = "application/json";
    const ANY_JOB: &'static str = "any";

    pub(in crate::server) fn router(runner: Option<JobRunner>) -> Router {
        Router::new()
            .route(Self::LIST_PATH, get(Self::list))
            .route(Self::STOP_PATH, post(Self::stop))
            .with_state(Self { runner })
    }

    fn list(State(answer): State<Self>) -> std::future::Ready<Response<Body>> {
        let records = answer.records();
        std::future::ready(Self::listed(records))
    }

    fn stop(State(answer): State<Self>, body: Bytes) -> std::future::Ready<Response<Body>> {
        let bytes: Vec<u8> = body.into();
        let id = String::from_utf8_lossy(&bytes).trim().to_owned();
        let stopped = answer.stopped(&id);
        std::future::ready(JobAnswer::answer(stopped, StatusCode::OK))
    }

    fn records(&self) -> Result<Vec<JobRecord>, Failure> {
        self.runner
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), JobRunner::list_all)
    }

    fn stopped(&self, id: &str) -> Result<JobRecord, Failure> {
        self.runner
            .as_ref()
            .ok_or_else(|| JobFailure::off(Self::ANY_JOB))
            .and_then(|runner| runner.stop_any(id))
    }

    fn listed(records: Result<Vec<JobRecord>, Failure>) -> Response<Body> {
        records.map_or_else(
            |failure| JobAnswer::answer(Err(failure), StatusCode::OK),
            |records| Self::json_list(&records),
        )
    }

    fn json_list(records: &[JobRecord]) -> Response<Body> {
        let list = Value::Array(records.iter().map(JobListing::operator_entry).collect());
        let mut response = Response::new(Body::from(list.to_string()));
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(Self::JSON));
        response
    }
}
