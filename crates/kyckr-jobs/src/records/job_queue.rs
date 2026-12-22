use super::{JobAbout, JobFailure, JobFolder, JobId, JobLimits, JobRecord, JobState, JobViewer};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use yckr_core::failure::Failure;

pub struct JobQueue {
    folder: Mutex<JobFolder>,
    keep: u64,
}

impl JobQueue {
    pub fn open(folder: JobFolder, keep: u64) -> Result<Self, Failure> {
        folder.recover(JobId::seconds())?;
        Ok(Self {
            folder: Mutex::new(folder),
            keep,
        })
    }

    pub fn add(&self, job: &str, limits: &JobLimits, input: Value) -> Result<JobRecord, Failure> {
        self.add_about(job, limits, input, JobAbout::default())
    }

    pub fn add_about(
        &self,
        job: &str,
        limits: &JobLimits,
        input: Value,
        about: JobAbout,
    ) -> Result<JobRecord, Failure> {
        let folder = self.locked();
        Self::add_in(&folder, job, limits, input, about)
    }

    pub fn add_by_server(
        &self,
        job: &str,
        limits: &JobLimits,
    ) -> Result<Option<JobRecord>, Failure> {
        let folder = self.locked();
        let waits = Self::waits_for_server(&folder.records()?, job);
        Self::add_unless_waiting(&folder, job, limits, waits)
    }

    fn add_unless_waiting(
        folder: &JobFolder,
        job: &str,
        limits: &JobLimits,
        waits: bool,
    ) -> Result<Option<JobRecord>, Failure> {
        if waits {
            return Ok(None);
        }
        Self::add_in(folder, job, limits, Value::Null, JobAbout::by_server()).map(Some)
    }

    fn add_in(
        folder: &JobFolder,
        job: &str,
        limits: &JobLimits,
        input: Value,
        about: JobAbout,
    ) -> Result<JobRecord, Failure> {
        Self::check_room(folder, job, limits)?;
        let record = JobRecord::new(
            JobId::next(),
            job.to_owned(),
            limits.restart,
            input,
            JobId::seconds(),
        )
        .with_about(about);
        folder.save(&record)?;
        Ok(record)
    }

    pub fn next_ready(&self, job: &str, limits: &JobLimits) -> Result<Option<JobRecord>, Failure> {
        let folder = self.locked();
        let records = folder.records()?;
        let ready = Self::ready(&records, job, limits).cloned();
        Self::start_ready(&folder, ready)
    }

    pub fn finish(&self, id: &str, state: JobState) -> Result<JobRecord, Failure> {
        let folder = self.locked();
        let record = Self::find(&folder, id)?;
        let finished = Self::changed(&folder, record, state)?;
        folder.remove_old(self.keep)?;
        Ok(finished)
    }

    pub fn finish_failed(&self, id: &str, error: &str) -> Result<JobRecord, Failure> {
        let folder = self.locked();
        let record = Self::find(&folder, id)?.with_error(error);
        let finished = Self::changed(&folder, record, JobState::Failed)?;
        folder.remove_old(self.keep)?;
        Ok(finished)
    }

    pub fn stop(&self, id: &str) -> Result<JobRecord, Failure> {
        let folder = self.locked();
        let record = Self::find(&folder, id)?;
        Self::stop_waiting(&folder, record)
    }

    pub fn list(&self, job: &str) -> Result<Vec<JobRecord>, Failure> {
        let folder = self.locked();
        let records = Self::of_job(folder.records()?, job);
        Ok(records
            .into_iter()
            .map(|record| folder.live_progress(record))
            .collect())
    }

    pub fn list_for(&self, job: &str, viewer: &JobViewer) -> Result<Vec<JobRecord>, Failure> {
        let mut records = self.list(job)?;
        records.retain(|record| viewer.sees(record));
        Ok(records)
    }

    pub fn find_for(&self, job: &str, id: &str, viewer: &JobViewer) -> Result<JobRecord, Failure> {
        self.list_for(job, viewer)?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or_else(|| JobFailure::unknown(id))
    }

    pub fn clear_finished(&self, job: &str, viewer: &JobViewer) -> Result<usize, Failure> {
        let folder = self.locked();
        let finished = Self::finished_for(folder.records()?, job, viewer);
        finished
            .iter()
            .try_for_each(|record| folder.remove(record))?;
        Ok(finished.len())
    }

    #[must_use]
    pub fn progress_path(&self, id: &str) -> PathBuf {
        self.locked().progress_path(id)
    }

    pub fn interrupt_running(&self) -> Result<usize, Failure> {
        let folder = self.locked();
        let running = Self::in_state(folder.records()?, JobState::Running);
        let count = running.len();
        running.into_iter().try_for_each(|record| {
            Self::changed(&folder, record, JobState::Interrupted).map(drop)
        })?;
        Ok(count)
    }

    fn locked(&self) -> MutexGuard<'_, JobFolder> {
        self.folder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waits_for_server(records: &[JobRecord], job: &str) -> bool {
        records
            .iter()
            .filter(|record| (record.state, record.job.as_str()) == (JobState::Waiting, job))
            .any(|record| JobAbout::is_by_server(record.owner.as_deref()))
    }

    fn check_room(folder: &JobFolder, job: &str, limits: &JobLimits) -> Result<(), Failure> {
        if folder.has_room(job, limits)? {
            return Ok(());
        }
        Err(JobFailure::full(job))
    }

    fn ready<'a>(records: &'a [JobRecord], job: &str, limits: &JobLimits) -> Option<&'a JobRecord> {
        let running = Self::count(records, job, JobState::Running);
        let room = u64::try_from(running).unwrap_or(u64::MAX) < limits.most_at_once;
        Self::oldest_waiting(records, job).filter(|_| room)
    }

    fn oldest_waiting<'a>(records: &'a [JobRecord], job: &str) -> Option<&'a JobRecord> {
        records
            .iter()
            .filter(|record| (record.state, record.job.as_str()) == (JobState::Waiting, job))
            .min_by_key(|record| (record.created, record.id.clone()))
    }

    fn count(records: &[JobRecord], job: &str, state: JobState) -> usize {
        records
            .iter()
            .filter(|record| (record.state, record.job.as_str()) == (state, job))
            .count()
    }

    fn start_ready(
        folder: &JobFolder,
        ready: Option<JobRecord>,
    ) -> Result<Option<JobRecord>, Failure> {
        match ready {
            Some(record) => Self::changed(folder, record, JobState::Running).map(Some),
            None => Ok(None),
        }
    }

    fn find(folder: &JobFolder, id: &str) -> Result<JobRecord, Failure> {
        folder
            .records()?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or_else(|| JobFailure::unknown(id))
    }

    fn stop_waiting(folder: &JobFolder, record: JobRecord) -> Result<JobRecord, Failure> {
        if record.state == JobState::Waiting {
            return Self::changed(folder, record, JobState::Stopped);
        }
        Ok(record)
    }

    fn changed(
        folder: &JobFolder,
        mut record: JobRecord,
        state: JobState,
    ) -> Result<JobRecord, Failure> {
        record.change_to(state, JobId::seconds())?;
        Self::keep_finished_progress(folder, &mut record);
        folder.save(&record)?;
        Ok(record)
    }

    fn keep_finished_progress(folder: &JobFolder, record: &mut JobRecord) {
        if record.state.is_finished() {
            folder.keep_progress(record);
        }
    }

    fn of_job(records: Vec<JobRecord>, job: &str) -> Vec<JobRecord> {
        let mut listed: Vec<JobRecord> = records
            .into_iter()
            .filter(|record| record.job == job)
            .collect();
        listed.sort_by_key(|record| (record.created, record.id.clone()));
        listed
    }

    fn finished_for(records: Vec<JobRecord>, job: &str, viewer: &JobViewer) -> Vec<JobRecord> {
        records
            .into_iter()
            .filter(|record| record.job == job)
            .filter(|record| record.state.is_finished())
            .filter(|record| viewer.sees(record))
            .collect()
    }

    fn in_state(records: Vec<JobRecord>, state: JobState) -> Vec<JobRecord> {
        records
            .into_iter()
            .filter(|record| record.state == state)
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobQueue;
    use crate::records::{
        JobAbout, JobFailure, JobFolder, JobLimits, JobRecord, JobState, JobViewer,
    };
    use crate::settings::JobSettings;
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::Arc;
    use tempfile::TempDir;

    fn settings() -> JobSettings {
        JobSettings {
            folder: PathBuf::from("data/jobs"),
            keep: 2,
        }
    }

    fn limits(at_once: u64, waiting: u64, restart: bool) -> JobLimits {
        JobLimits {
            most_seconds: 60,
            most_at_once: at_once,
            most_waiting: waiting,
            restart,
        }
    }

    fn queue(root: &TempDir) -> JobQueue {
        let folder = JobFolder::open(root.path(), &settings()).expect("folder");
        JobQueue::open(folder, 2).expect("queue")
    }

    fn code(failure: &yckr_core::failure::Failure) -> String {
        failure.to_string()
    }

    #[test]
    fn an_added_job_is_listed_as_waiting_with_its_input() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let record = jobs
            .add("mirror", &limits(1, 5, false), json!({"bucket": "a"}))
            .expect("add");
        let listed = jobs.list("mirror").expect("list");
        assert_eq!(listed, vec![record]);
        assert_eq!(listed[0].state, JobState::Waiting);
        assert_eq!(listed[0].input, json!({"bucket": "a"}));
        assert!(jobs.list("other").expect("list").is_empty());
    }

    #[test]
    fn too_many_waiting_jobs_are_refused_with_ky2234_and_nothing_is_added() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 2, false);
        jobs.add("mirror", &rule, json!(null)).expect("first");
        jobs.add("mirror", &rule, json!(null)).expect("second");
        let refused = jobs.add("mirror", &rule, json!(null)).expect_err("third");
        assert!(
            code(&refused).contains(&format!("KY{}", JobFailure::FULL)),
            "{refused}"
        );
        assert_eq!(jobs.list("mirror").expect("list").len(), 2);
    }

    #[test]
    fn the_server_adds_one_run_and_no_second_while_it_waits() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        let first = jobs.add_by_server("mirror", &rule).expect("first");
        assert_eq!(first.expect("run").owner.as_deref(), Some("server:start"));
        assert_eq!(jobs.add_by_server("mirror", &rule).expect("second"), None);
        assert!(jobs.add_by_server("other", &rule).expect("other").is_some());
        drop(jobs.next_ready("mirror", &rule).expect("ready"));
        assert!(jobs.add_by_server("mirror", &rule).expect("next").is_some());
    }

    #[test]
    fn a_run_of_a_worker_or_the_server_is_seen_by_everyone_viewers_only() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        drop(jobs.add_by_server("mirror", &rule).expect("server"));
        let about = JobAbout::by_worker("beat", None);
        drop(
            jobs.add_about("mirror", &rule, json!(1), about)
                .expect("worker"),
        );
        let person = JobViewer::owner(Some(String::from("user:beat")));
        let seen = |viewer: &JobViewer| jobs.list_for("mirror", viewer).expect("list").len();
        assert_eq!(seen(&JobViewer::everyone()), 2);
        assert_eq!(seen(&person), 0);
        assert_eq!(seen(&JobViewer::owner(None)), 0);
    }

    #[test]
    fn a_job_that_never_waits_starts_while_a_place_is_free() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 0, false);
        let first = jobs.add("mirror", &rule, json!(null)).expect("first");
        drop(jobs.next_ready("mirror", &rule).expect("ready"));
        let refused = jobs.add("mirror", &rule, json!(null)).expect_err("full");
        assert!(JobFailure::is_full(&refused), "{refused}");
        drop(jobs.finish(&first.id, JobState::Done).expect("finish"));
        assert!(jobs.add("mirror", &rule, json!(null)).is_ok());
    }

    #[test]
    fn parallel_adds_never_pass_the_most_waiting() {
        let root = TempDir::new().expect("root");
        let jobs = Arc::new(queue(&root));
        let rule = limits(1, 5, false);
        let threads: Vec<_> = (0..16)
            .map(|_| {
                let jobs = Arc::clone(&jobs);
                std::thread::spawn(move || jobs.add("mirror", &rule, json!(null)).is_ok())
            })
            .collect();
        let added = threads
            .into_iter()
            .map(|thread| thread.join().expect("join"))
            .filter(|ok| *ok)
            .count();
        assert_eq!(added, 5);
        assert_eq!(jobs.list("mirror").expect("list").len(), 5);
    }

    #[test]
    fn parallel_starts_never_pass_the_most_at_once() {
        let root = TempDir::new().expect("root");
        let jobs = Arc::new(queue(&root));
        let rule = limits(2, 20, false);
        (0..10).for_each(|_| drop(jobs.add("mirror", &rule, json!(null)).expect("add")));
        let threads: Vec<_> = (0..10)
            .map(|_| {
                let jobs = Arc::clone(&jobs);
                std::thread::spawn(move || {
                    jobs.next_ready("mirror", &rule).expect("ready").is_some()
                })
            })
            .collect();
        let started = threads
            .into_iter()
            .map(|thread| thread.join().expect("join"))
            .filter(|ok| *ok)
            .count();
        assert_eq!(started, 2);
    }

    #[test]
    fn a_finished_job_frees_its_place_for_the_oldest_waiting_job() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        let first = jobs.add("mirror", &rule, json!(1)).expect("first");
        let second = jobs.add("mirror", &rule, json!(2)).expect("second");
        let running = jobs
            .next_ready("mirror", &rule)
            .expect("ready")
            .expect("one");
        assert_eq!(running.id, first.id);
        assert!(jobs.next_ready("mirror", &rule).expect("ready").is_none());
        let done = jobs.finish(&first.id, JobState::Done).expect("finish");
        assert_eq!(done.state, JobState::Done);
        let next = jobs
            .next_ready("mirror", &rule)
            .expect("ready")
            .expect("two");
        assert_eq!(next.id, second.id);
    }

    #[test]
    fn stopping_a_waiting_job_marks_it_stopped_and_it_never_starts() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        let record = jobs.add("mirror", &rule, json!(null)).expect("add");
        assert_eq!(
            jobs.stop(&record.id).expect("stop").state,
            JobState::Stopped
        );
        assert!(jobs.next_ready("mirror", &rule).expect("ready").is_none());
    }

    #[test]
    fn stopping_a_running_job_leaves_the_end_to_its_process() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        let record = jobs.add("mirror", &rule, json!(null)).expect("add");
        drop(jobs.next_ready("mirror", &rule).expect("ready"));
        assert_eq!(
            jobs.stop(&record.id).expect("stop").state,
            JobState::Running
        );
        assert_eq!(
            jobs.finish(&record.id, JobState::Stopped)
                .expect("end")
                .state,
            JobState::Stopped
        );
    }

    #[test]
    fn an_unknown_id_is_refused_with_ky2235() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let refused = jobs.stop("nothere").expect_err("unknown");
        assert!(
            code(&refused).contains(&format!("KY{}", JobFailure::UNKNOWN)),
            "{refused}"
        );
        let refused = jobs.finish("nothere", JobState::Done).expect_err("unknown");
        assert!(
            code(&refused).contains(&format!("KY{}", JobFailure::UNKNOWN)),
            "{refused}"
        );
    }

    #[test]
    fn shutdown_interrupts_running_jobs_and_keeps_waiting_jobs() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 5, false);
        let first = jobs.add("mirror", &rule, json!(null)).expect("first");
        let second = jobs.add("mirror", &rule, json!(null)).expect("second");
        drop(jobs.next_ready("mirror", &rule).expect("ready"));
        assert_eq!(jobs.interrupt_running().expect("interrupt"), 1);
        let listed = jobs.list("mirror").expect("list");
        assert_eq!(
            (listed[0].id.as_str(), listed[0].state),
            (first.id.as_str(), JobState::Interrupted)
        );
        assert_eq!(
            (listed[1].id.as_str(), listed[1].state),
            (second.id.as_str(), JobState::Waiting)
        );
    }

    #[test]
    fn an_interrupted_job_starts_again_only_when_it_says_restart() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let once = jobs
            .add("once", &limits(1, 5, false), json!(null))
            .expect("once");
        let again = jobs
            .add("again", &limits(1, 5, true), json!(null))
            .expect("again");
        drop(
            jobs.next_ready("once", &limits(1, 5, false))
                .expect("ready"),
        );
        drop(
            jobs.next_ready("again", &limits(1, 5, true))
                .expect("ready"),
        );
        drop(jobs);
        let reopened = queue(&root);
        assert_eq!(
            reopened.list("once").expect("list")[0].state,
            JobState::Interrupted
        );
        assert_eq!(
            reopened.list("again").expect("list")[0].state,
            JobState::Waiting
        );
        assert_eq!(reopened.list("once").expect("list")[0].id, once.id);
        assert_eq!(reopened.list("again").expect("list")[0].id, again.id);
    }

    #[test]
    fn finished_jobs_over_keep_are_removed() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let rule = limits(1, 10, false);
        let ids: Vec<String> = (0..3)
            .map(|_| jobs.add("mirror", &rule, json!(null)).expect("add").id)
            .collect();
        for id in &ids {
            drop(jobs.finish(id, JobState::Stopped).expect("stop"));
        }
        assert_eq!(jobs.list("mirror").expect("list").len(), 2);
    }

    fn owned(jobs: &JobQueue, owner: &str) -> JobRecord {
        let about = JobAbout::new(Some(owner.into()), Some("Copy 3 items".into()));
        jobs.add_about("mirror", &limits(3, 5, false), json!(null), about)
            .expect("add")
    }

    fn only(owner: &str) -> JobViewer {
        JobViewer::owner(Some(owner.into()))
    }

    #[test]
    fn an_owner_sees_only_their_own_jobs_and_everyone_sees_all() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let mine = owned(&jobs, "ada");
        owned(&jobs, "bob");
        let seen = jobs.list_for("mirror", &only("ada")).expect("list");
        assert_eq!(seen, vec![mine]);
        let all = jobs
            .list_for("mirror", &JobViewer::everyone())
            .expect("list");
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn a_caller_without_a_name_sees_no_job_even_one_without_an_owner() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        jobs.add("mirror", &limits(1, 5, false), json!(null))
            .expect("add");
        let seen = jobs.list_for("mirror", &JobViewer::owner(None));
        assert_eq!(seen.expect("list"), Vec::new());
    }

    #[test]
    fn a_job_of_another_owner_is_unknown() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let theirs = owned(&jobs, "bob");
        let refused = jobs
            .find_for("mirror", &theirs.id, &only("ada"))
            .expect_err("unknown");
        let missing = jobs
            .find_for("mirror", "nothere", &only("ada"))
            .expect_err("unknown");
        assert_eq!(
            code(&refused).replace(&theirs.id, "ID"),
            code(&missing).replace("nothere", "ID")
        );
    }

    #[test]
    fn a_failed_job_keeps_its_title_and_a_short_failure_message() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let id = owned(&jobs, "ada").id;
        let rule = limits(1, 5, false);
        jobs.next_ready("mirror", &rule).expect("ready");
        jobs.finish_failed(&id, &"x".repeat(900)).expect("finish");
        let listed = jobs.list("mirror").expect("list");
        assert_eq!(listed[0].state, JobState::Failed);
        assert_eq!(listed[0].title.as_deref(), Some("Copy 3 items"));
        assert_eq!(listed[0].error.as_deref().map(str::len), Some(500));
    }

    #[test]
    fn clearing_removes_only_the_finished_jobs_of_the_caller() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let finished = owned(&jobs, "ada");
        let waiting = owned(&jobs, "ada");
        let theirs = owned(&jobs, "bob");
        jobs.stop(&finished.id).expect("stop");
        jobs.stop(&theirs.id).expect("stop");
        let cleared = jobs.clear_finished("mirror", &only("ada")).expect("clear");
        assert_eq!(cleared, 1);
        let left = jobs.list("mirror").expect("list");
        let mut left: Vec<&str> = left.iter().map(|record| record.id.as_str()).collect();
        let mut expected = vec![waiting.id.as_str(), theirs.id.as_str()];
        left.sort_unstable();
        expected.sort_unstable();
        assert_eq!(left, expected);
    }

    #[test]
    fn clearing_for_everyone_keeps_the_jobs_of_another_name() {
        let root = TempDir::new().expect("root");
        let jobs = queue(&root);
        let other = jobs
            .add("other", &limits(1, 5, false), json!(null))
            .expect("add");
        let mine = owned(&jobs, "ada");
        jobs.stop(&other.id).expect("stop");
        jobs.stop(&mine.id).expect("stop");
        let cleared = jobs.clear_finished("mirror", &JobViewer::everyone());
        assert_eq!(cleared.expect("clear"), 1);
        assert_eq!(jobs.list("other").expect("list").len(), 1);
    }
}
