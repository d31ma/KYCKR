use super::{JobFailure, JobFolder, JobId, JobLimits, JobRecord, JobState};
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
        let folder = self.locked();
        Self::check_room(&folder, job, limits)?;
        let record = JobRecord::new(
            JobId::next(),
            job.to_owned(),
            limits.restart,
            input,
            JobId::seconds(),
        );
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

    fn check_room(folder: &JobFolder, job: &str, limits: &JobLimits) -> Result<(), Failure> {
        if folder.has_room_for_waiting(job, limits)? {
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
    use crate::records::{JobFailure, JobFolder, JobLimits, JobState};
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
}
