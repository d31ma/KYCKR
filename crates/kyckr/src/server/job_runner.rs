use super::job_caller::JobCaller;
use super::job_error::JobError;
use super::job_input::JobInput;
use super::job_listing::JobListing;
use super::server_jobs::ServerJobs;
use crate::Failure;
use crate::handler::{HandlerCancellation, HandlerSource, HandlerSupervisor, JobProcess};
use kyckr_handler::JobOutcome;
use kyckr_jobs::records::{
    JobAbout, JobFailure, JobLimits, JobQueue, JobRecord, JobState, JobText, JobViewer,
};
use kyckr_jobs::settings::JobListSettings;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerRequest, HttpMethod};

pub(in crate::server) type JobEntry = (JobLimits, HandlerSource, String, Option<Arc<JobInput>>);

#[derive(Clone)]
pub(in crate::server) struct JobRunner {
    queue: Arc<JobQueue>,
    lists: Arc<JobListSettings>,
    server_jobs: Arc<ServerJobs>,
    jobs: Arc<HashMap<String, JobEntry>>,
    supervisor: Arc<HandlerSupervisor>,
    running: Arc<Mutex<HashMap<String, HandlerCancellation>>>,
    tasks: TaskTracker,
    stopping: CancellationToken,
}

impl JobRunner {
    const OPERATION: &'static str = "worker.run";

    pub(in crate::server) fn new(
        queue: JobQueue,
        (lists, server_jobs): (JobListSettings, ServerJobs),
        jobs: HashMap<String, JobEntry>,
        supervisor: &Arc<HandlerSupervisor>,
    ) -> Self {
        Self {
            queue: Arc::new(queue),
            lists: Arc::new(lists),
            server_jobs: Arc::new(server_jobs),
            jobs: Arc::new(jobs),
            supervisor: Arc::clone(supervisor),
            running: Arc::new(Mutex::new(HashMap::new())),
            tasks: TaskTracker::new(),
            stopping: CancellationToken::new(),
        }
    }

    pub(in crate::server) fn start(
        &self,
        job: &str,
        input: Value,
        caller: JobCaller<'_>,
    ) -> Result<JobRecord, Failure> {
        let about = caller.about(self.title(&input))?;
        self.start_about(job, input, about)
    }

    pub(in crate::server) fn start_by_worker(
        &self,
        job: &str,
        input: Value,
        worker: &str,
    ) -> Result<JobRecord, Failure> {
        let about = JobAbout::by_worker(worker, self.title(&input));
        self.start_about(job, input, about)
    }

    fn start_about(&self, job: &str, input: Value, about: JobAbout) -> Result<JobRecord, Failure> {
        let limits = self.limits(job)?;
        let record = self.queue.add_about(job, &limits, input, about)?;
        Self::log(&record, "waiting");
        self.pump(job);
        Ok(record)
    }

    pub(in crate::server) fn stop(
        &self,
        job: &str,
        id: &str,
        caller: JobCaller<'_>,
    ) -> Result<JobRecord, Failure> {
        let viewer = self.viewer(caller);
        self.stop_seen(job, id, &viewer)
    }

    fn stop_seen(&self, job: &str, id: &str, viewer: &JobViewer) -> Result<JobRecord, Failure> {
        let record = self.queue.find_for(job, id, viewer)?;
        let stopped = self.queue.stop(&record.id)?;
        self.cancel(&stopped.id);
        Ok(stopped)
    }

    pub(in crate::server) fn clear(
        &self,
        job: &str,
        caller: JobCaller<'_>,
    ) -> Result<usize, Failure> {
        self.queue.clear_finished(job, &self.viewer(caller))
    }

    pub(in crate::server) fn stop_any(&self, id: &str) -> Result<JobRecord, Failure> {
        let job = self.job_of(id)?;
        self.stop_seen(&job, id, &JobViewer::everyone())
    }

    pub(in crate::server) fn listing(&self, job: &str, caller: JobCaller<'_>) -> Value {
        let records = self.queue.list_for(job, &self.viewer(caller));
        Self::entries(records)
    }

    pub(in crate::server) fn list_all(&self) -> Result<Vec<JobRecord>, Failure> {
        let names = self.job_names();
        self.records_of(&names)
    }

    pub(in crate::server) fn start_with_server(&self) {
        self.server_jobs
            .names()
            .for_each(|job| self.start_by_server(job));
        self.jobs.keys().for_each(|job| self.pump(job));
    }

    pub(in crate::server) async fn shutdown(&self, deadline: Instant) {
        self.stopping.cancel();
        self.cancel_all();
        self.tasks.close();
        let _ended = tokio::time::timeout_at(deadline, self.tasks.wait()).await;
        self.interrupt_left();
    }

    fn start_by_server(&self, job: &str) {
        let added = self
            .limits(job)
            .and_then(|limits| self.queue.add_by_server(job, &limits));
        Self::log_added(job, added);
        self.pump(job);
    }

    fn log_added(job: &str, added: Result<Option<JobRecord>, Failure>) {
        match added {
            Ok(record) => record
                .iter()
                .for_each(|record| Self::log(record, JobState::Waiting.text())),
            Err(failure) => eprintln!("Job '{job}' was not started with the server: {failure}"),
        }
    }

    fn restart_after(&self, record: &JobRecord, state: JobState, ran: Duration) {
        let by_server = JobAbout::is_by_server(record.owner.as_deref());
        if (by_server, state) == (true, JobState::Failed) {
            self.restart_later(&record.job, ran);
        }
    }

    fn restart_later(&self, job: &str, ran: Duration) {
        self.server_jobs
            .wait_after_failure(job, ran)
            .iter()
            .for_each(|wait| self.spawn_restart(job.to_owned(), *wait));
    }

    fn spawn_restart(&self, job: String, wait: Duration) {
        let runner = self.clone();
        self.tasks
            .spawn(async move { runner.restart(&job, wait).await });
    }

    async fn restart(&self, job: &str, wait: Duration) {
        tokio::select! {
            biased;
            () = self.stopping.cancelled() => {}
            () = tokio::time::sleep(wait) => self.start_by_server(job),
        }
    }

    fn limits(&self, job: &str) -> Result<JobLimits, Failure> {
        self.jobs
            .get(job)
            .map(|entry| entry.0)
            .ok_or_else(|| JobFailure::unknown(job))
    }

    fn viewer(&self, caller: JobCaller<'_>) -> JobViewer {
        caller.viewer(self.lists.admin_role.as_deref())
    }

    fn title(&self, input: &Value) -> Option<String> {
        let field = self.lists.title_field.as_deref()?;
        JobText::title(input.get(field)?.as_str()?)
    }

    fn job_of(&self, id: &str) -> Result<String, Failure> {
        self.list_all()?
            .into_iter()
            .find(|record| record.id == id)
            .map(|record| record.job)
            .ok_or_else(|| JobFailure::unknown(id))
    }

    fn job_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.jobs.keys().cloned().collect();
        names.sort();
        names
    }

    fn records_of(&self, names: &[String]) -> Result<Vec<JobRecord>, Failure> {
        let mut records = Vec::new();
        for name in names {
            records.extend(self.queue.list(name)?);
        }
        Ok(records)
    }

    fn entries(records: Result<Vec<JobRecord>, Failure>) -> Value {
        records.map_or_else(
            |failure| {
                Self::report(&failure);
                Value::Array(Vec::new())
            },
            |records| Value::Array(records.iter().map(JobListing::route_entry).collect()),
        )
    }

    fn running_jobs(&self) -> MutexGuard<'_, HashMap<String, HandlerCancellation>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cancel(&self, id: &str) {
        self.running_jobs()
            .get(id)
            .iter()
            .for_each(|stop| stop.cancel());
    }

    fn cancel_all(&self) {
        self.running_jobs()
            .values()
            .for_each(HandlerCancellation::cancel);
    }

    fn pump(&self, job: &str) {
        let entry = self.entry(job);
        if let Some(entry) = entry {
            self.pump_ready(job, &entry);
        }
    }

    fn entry(&self, job: &str) -> Option<JobEntry> {
        let open = !self.stopping.is_cancelled();
        self.jobs.get(job).cloned().filter(|_| open)
    }

    fn pump_ready(&self, job: &str, entry: &JobEntry) {
        while let Some(record) = self.next_ready(job, &entry.0) {
            self.spawn(record, entry.clone());
        }
    }

    fn next_ready(&self, job: &str, limits: &JobLimits) -> Option<JobRecord> {
        self.queue
            .next_ready(job, limits)
            .map_err(|failure| Self::report(&failure))
            .ok()
            .flatten()
    }

    fn spawn(&self, record: JobRecord, entry: JobEntry) {
        let stop = HandlerCancellation::default();
        self.running_jobs().insert(record.id.clone(), stop.clone());
        Self::log(&record, "running");
        let runner = self.clone();
        self.tasks.spawn(Box::pin(
            async move { runner.run(record, entry, stop).await },
        ));
    }

    async fn run(self, record: JobRecord, entry: JobEntry, stop: HandlerCancellation) {
        let started = Instant::now();
        let outcome = self.outcome(&record, entry, stop).await;
        self.running_jobs().remove(&record.id);
        let state = Self::state_after(&outcome, self.stopping.is_cancelled());
        self.end(&record, state, &outcome);
        self.restart_after(&record, state, started.elapsed());
        self.pump(&record.job);
    }

    async fn outcome(
        &self,
        record: &JobRecord,
        entry: JobEntry,
        stop: HandlerCancellation,
    ) -> JobOutcome {
        match Self::refusal(record, entry.3.as_deref()) {
            Some(refusal) => refusal,
            None => self.process_outcome(record, entry, stop).await,
        }
    }

    fn refusal(record: &JobRecord, input: Option<&JobInput>) -> Option<JobOutcome> {
        input?.refusal(&record.id, &record.input)
    }

    async fn process_outcome(
        &self,
        record: &JobRecord,
        entry: JobEntry,
        stop: HandlerCancellation,
    ) -> JobOutcome {
        let (limits, source, relative, input) = entry;
        let process = JobProcess::new(Duration::from_secs(limits.most_seconds), stop)
            .with_progress_file(self.queue.progress_path(&record.id));
        let request = Self::request(record, &relative, input.as_deref().map(JobInput::model));
        process.run(&self.supervisor, &source, &request).await
    }

    fn request(record: &JobRecord, relative: &str, model: Option<&str>) -> HandlerRequest {
        let mut request =
            HandlerRequest::route(record.id.clone(), format!("/{relative}"), HttpMethod::Post);
        request.operation = String::from(Self::OPERATION);
        request.body = Some(HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: record.input.to_string(),
        });
        request.arguments = model.map(|_| vec![record.input.clone()]);
        request
    }

    fn state_after(outcome: &JobOutcome, shutting_down: bool) -> JobState {
        match outcome {
            JobOutcome::Finished(response) if (200..400).contains(&response.status) => {
                JobState::Done
            }
            JobOutcome::Stopped if shutting_down => JobState::Interrupted,
            JobOutcome::Stopped => JobState::Stopped,
            JobOutcome::Finished(_) | JobOutcome::Failed(_) | JobOutcome::TimedOut => {
                JobState::Failed
            }
        }
    }

    fn end(&self, record: &JobRecord, state: JobState, outcome: &JobOutcome) {
        Self::log(record, state.text());
        let _saved = self
            .save_end(&record.id, state, outcome)
            .map_err(|failure| Self::report(&failure));
    }

    fn save_end(
        &self,
        id: &str,
        state: JobState,
        outcome: &JobOutcome,
    ) -> Result<JobRecord, Failure> {
        if state == JobState::Failed {
            return self.queue.finish_failed(id, &JobError::text(outcome));
        }
        self.queue.finish(id, state)
    }

    fn interrupt_left(&self) {
        if let Err(failure) = self.queue.interrupt_running() {
            Self::report(&failure);
        }
    }

    fn log(record: &JobRecord, state: &str) {
        eprintln!("Job '{}' {} is {state}.", record.job, record.id);
    }

    fn report(failure: &Failure) {
        eprintln!("A job record could not be changed: {failure}");
    }
}

#[cfg(test)]
mod tests {
    use super::JobRunner;
    use kyckr_jobs::records::JobRecord;
    use serde_json::{Value, json};
    use yckr_contracts::HandlerRequest;

    struct JobRequestTests;

    impl JobRequestTests {
        const RELATIVE: &'static str = "server/workers/mirror.hpp";
        const MODEL: &'static str = "Mirror";
        const LARGEST_FRAME: usize = 16 * 1024 * 1024;
        const LARGEST_ROUTE_ANSWER: usize = 1024 * 1024;
        const ROOM_FOR_OTHER_FIELDS: usize = 1024;

        fn request(input: &Value, model: Option<&str>) -> HandlerRequest {
            let (id, job) = (String::from("a1"), String::from("mirror"));
            let record = JobRecord::new(id, job, false, input.clone(), 1);
            JobRunner::request(&record, Self::RELATIVE, model)
        }

        fn named(length: usize) -> Value {
            json!({ "name": "a".repeat(length) })
        }

        fn frame_bytes(input: &Value) -> usize {
            json!(Self::request(input, Some(Self::MODEL)))
                .to_string()
                .len()
        }
    }

    #[test]
    fn a_job_with_an_input_gets_it_as_its_first_argument_and_as_its_body() {
        let input = json!({ "name": "photos" });
        let request = JobRequestTests::request(&input, Some(JobRequestTests::MODEL));
        assert_eq!(request.arguments, Some(vec![input.clone()]));
        assert_eq!(request.body.map(|body| body.data), Some(input.to_string()));
    }

    #[test]
    fn a_job_without_an_input_gets_no_arguments() {
        let request = JobRequestTests::request(&Value::Null, None);
        assert_eq!(request.arguments, None);
    }

    #[test]
    fn an_input_fits_in_a_frame_up_to_about_half_of_its_size() {
        let half = JobRequestTests::LARGEST_FRAME / 2;
        let fits = JobRequestTests::named(half - JobRequestTests::ROOM_FOR_OTHER_FIELDS);
        let too_large = JobRequestTests::named(half);
        assert!(JobRequestTests::frame_bytes(&fits) <= JobRequestTests::LARGEST_FRAME);
        assert!(JobRequestTests::frame_bytes(&too_large) > JobRequestTests::LARGEST_FRAME);
    }

    #[test]
    fn the_largest_input_of_a_route_fits_when_every_character_is_escaped() {
        let input = json!("\"".repeat(JobRequestTests::LARGEST_ROUTE_ANSWER / 2));
        assert!(JobRequestTests::frame_bytes(&input) <= JobRequestTests::LARGEST_FRAME);
    }
}
