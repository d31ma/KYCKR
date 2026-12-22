use super::job_caller::JobCaller;
use super::{JobRunner, ServerResponse};
use crate::Failure;
use axum::body::{Body, Bytes};
use axum::http::header::{CONTENT_TYPE, RETRY_AFTER};
use axum::http::{HeaderValue, Response, StatusCode};
use kyckr_jobs::records::{JobFailure, JobRecord};
use serde_json::{Value, json};
use yckr_core::plan::Route;

pub(in crate::server) struct JobAnswer;

impl JobAnswer {
    const ANSWER_BYTES: usize = 1024 * 1024;
    const RETRY_SECONDS: &'static str = "30";
    const JSON: &'static str = "application/json";

    pub(in crate::server) async fn apply(
        runner: Option<&JobRunner>,
        mapping: &Route,
        identity: Option<&Value>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let caller = JobCaller::new(mapping, identity);
        let answer = Self::answer_start(runner, mapping, caller, answer).await;
        let answer = Self::answer_stop(runner, mapping, caller, answer).await;
        Self::answer_clear(runner, mapping, caller, answer)
    }

    async fn answer_start(
        runner: Option<&JobRunner>,
        mapping: &Route,
        caller: JobCaller<'_>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let job = mapping
            .starts_job
            .as_deref()
            .filter(|_| answer.status().is_success());
        match job {
            Some(job) => Self::start_job(runner, job, caller, answer).await,
            None => answer,
        }
    }

    async fn answer_stop(
        runner: Option<&JobRunner>,
        mapping: &Route,
        caller: JobCaller<'_>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let job = mapping
            .stops_job
            .as_deref()
            .filter(|_| answer.status().is_success());
        match job {
            Some(job) => Self::stop_job(runner, job, caller, answer).await,
            None => answer,
        }
    }

    fn answer_clear(
        runner: Option<&JobRunner>,
        mapping: &Route,
        caller: JobCaller<'_>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let job = mapping
            .clears_jobs
            .as_deref()
            .filter(|_| answer.status().is_success());
        match job {
            Some(job) => Self::clear_jobs(runner, job, caller),
            None => answer,
        }
    }

    fn clear_jobs(runner: Option<&JobRunner>, job: &str, caller: JobCaller<'_>) -> Response<Body> {
        let cleared = runner
            .ok_or_else(|| JobFailure::off(job))
            .and_then(|runner| runner.clear(job, caller));
        cleared.map_or_else(
            |failure| Self::refused(&failure),
            |cleared| Self::json(&json!({ "job": job, "cleared": cleared }), StatusCode::OK),
        )
    }

    async fn start_job(
        runner: Option<&JobRunner>,
        job: &str,
        caller: JobCaller<'_>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let bytes = Self::bytes(answer).await;
        let input = Self::input(&bytes);
        let started = runner
            .ok_or_else(|| JobFailure::off(job))
            .and_then(|runner| runner.start(job, input, caller));
        Self::answer(started, StatusCode::ACCEPTED)
    }

    async fn stop_job(
        runner: Option<&JobRunner>,
        job: &str,
        caller: JobCaller<'_>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let bytes = Self::bytes(answer).await;
        let id = Self::id(&bytes);
        let stopped = runner
            .ok_or_else(|| JobFailure::off(job))
            .and_then(|runner| runner.stop(job, &id, caller));
        Self::answer(stopped, StatusCode::OK)
    }

    async fn bytes(answer: Response<Body>) -> Bytes {
        axum::body::to_bytes(answer.into_body(), Self::ANSWER_BYTES)
            .await
            .unwrap_or_default()
    }

    fn input(bytes: &Bytes) -> Value {
        serde_json::from_slice::<Value>(bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(bytes).into_owned()))
    }

    fn id(bytes: &Bytes) -> String {
        serde_json::from_slice::<String>(bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(bytes).trim().to_owned())
    }

    pub(in crate::server) fn answer(
        result: Result<JobRecord, Failure>,
        status: StatusCode,
    ) -> Response<Body> {
        Self::answer_with(result, status)
    }

    fn answer_with(result: Result<JobRecord, Failure>, status: StatusCode) -> Response<Body> {
        result.map_or_else(
            |failure| Self::refused(&failure),
            |record| Self::record(&record, status),
        )
    }

    fn record(record: &JobRecord, status: StatusCode) -> Response<Body> {
        let body = json!({ "id": record.id, "job": record.job, "state": record.state.text() });
        Self::json(&body, status)
    }

    fn json(body: &Value, status: StatusCode) -> Response<Body> {
        let mut response = Response::new(Body::from(body.to_string()));
        *response.status_mut() = status;
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(Self::JSON));
        response
    }

    fn refused(failure: &Failure) -> Response<Body> {
        let text = failure.to_string();
        Self::with_retry(ServerResponse::text(Self::status_for(&text), &text))
    }

    fn status_for(text: &str) -> StatusCode {
        let code = |number: u16| text.contains(&format!("KY{number}"));
        match () {
            () if code(JobFailure::FULL) || code(JobFailure::OFF) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            () if code(JobFailure::UNKNOWN) => StatusCode::NOT_FOUND,
            () if code(JobFailure::NO_OWNER) => StatusCode::FORBIDDEN,
            () => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn with_retry(mut response: Response<Body>) -> Response<Body> {
        if response.status() == StatusCode::SERVICE_UNAVAILABLE {
            response
                .headers_mut()
                .insert(RETRY_AFTER, HeaderValue::from_static(Self::RETRY_SECONDS));
        }
        response
    }
}
