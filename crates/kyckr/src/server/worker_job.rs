use super::JobRunner;
use crate::Failure;
use crate::project::ScheduledWorker;
use kyckr_jobs::records::JobFailure;
use serde_json::Value;
use std::path::Path;
use yckr_contracts::{HandlerBody, HandlerResponse};

pub(in crate::server) struct WorkerJob {
    runner: JobRunner,
    job: String,
    worker: String,
}

impl WorkerJob {
    pub(in crate::server) fn of(
        worker: &ScheduledWorker,
        runner: Option<&JobRunner>,
    ) -> Option<Self> {
        Some(Self {
            runner: runner?.clone(),
            job: worker.starts_job()?.to_owned(),
            worker: Self::name_of(worker.relative()),
        })
    }

    pub(in crate::server) fn start(&self, answer: &HandlerResponse) -> Result<(), Failure> {
        Self::input(answer).map_or(Ok(()), |input| self.start_with(input))
    }

    fn start_with(&self, input: Value) -> Result<(), Failure> {
        self.runner
            .start_by_worker(&self.job, input, &self.worker)
            .map(drop)
            .or_else(Self::ignore_full)
    }

    fn ignore_full(failure: Failure) -> Result<(), Failure> {
        if JobFailure::is_full(&failure) {
            return Ok(());
        }
        Err(failure)
    }

    fn input(answer: &HandlerResponse) -> Option<Value> {
        (200..400)
            .contains(&answer.status)
            .then_some(answer.body.as_ref())
            .flatten()
            .and_then(Self::value)
    }

    fn value(body: &HandlerBody) -> Option<Value> {
        let written = Some(body.data.trim()).filter(|text| !text.is_empty())?;
        let value = serde_json::from_str::<Value>(written)
            .unwrap_or_else(|_| Value::String(written.to_owned()));
        Some(value).filter(|value| !value.is_null())
    }

    fn name_of(relative: &str) -> String {
        Path::new(relative)
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    }
}
