use super::{JobFailure, JobProgress, JobState};
use serde_json::{Value, json};
use yckr_core::failure::Failure;

#[derive(Clone, Debug, PartialEq)]
pub struct JobRecord {
    pub id: String,
    pub job: String,
    pub state: JobState,
    pub restart: bool,
    pub created: u64,
    pub started: Option<u64>,
    pub ended: Option<u64>,
    pub input: Value,
    pub progress: Option<JobProgress>,
}

impl JobRecord {
    #[must_use]
    pub fn new(id: String, job: String, restart: bool, input: Value, now: u64) -> Self {
        Self {
            id,
            job,
            state: JobState::Waiting,
            restart,
            created: now,
            started: None,
            ended: None,
            input,
            progress: None,
        }
    }

    pub fn change_to(&mut self, next: JobState, now: u64) -> Result<(), Failure> {
        self.check_change(next)?;
        self.started = Self::started_after(next, self.started, now);
        self.ended = Self::ended_after(next, now);
        self.state = next;
        Ok(())
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut value = json!({
            "id": self.id,
            "job": self.job,
            "state": self.state.text(),
            "restart": self.restart,
            "created": self.created,
            "started": self.started,
            "ended": self.ended,
            "input": self.input,
        });
        Self::add_progress(&mut value, self.progress.as_ref());
        value
    }

    #[must_use]
    pub fn from_value(value: &Value) -> Option<Self> {
        Some(Self {
            id: value.get("id")?.as_str()?.to_owned(),
            job: value.get("job")?.as_str()?.to_owned(),
            state: JobState::from_text(value.get("state")?.as_str()?)?,
            restart: value.get("restart")?.as_bool()?,
            created: value.get("created")?.as_u64()?,
            started: value.get("started").and_then(Value::as_u64),
            ended: value.get("ended").and_then(Value::as_u64),
            input: value.get("input").cloned().unwrap_or(Value::Null),
            progress: value.get("progress").and_then(JobProgress::from_value),
        })
    }

    fn add_progress(value: &mut Value, progress: Option<&JobProgress>) {
        if let (Some(fields), Some(progress)) = (value.as_object_mut(), progress) {
            fields.insert(String::from("progress"), progress.to_value());
        }
    }

    fn check_change(&self, next: JobState) -> Result<(), Failure> {
        if self.state.can_change_to(next) {
            return Ok(());
        }
        Err(JobFailure::change(&self.id, self.state.text(), next.text()))
    }

    fn started_after(next: JobState, started: Option<u64>, now: u64) -> Option<u64> {
        if next == JobState::Running {
            return Some(now);
        }
        started
    }

    fn ended_after(next: JobState, now: u64) -> Option<u64> {
        next.is_finished().then_some(now)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobRecord;
    use crate::records::JobState;
    use serde_json::json;

    fn record() -> JobRecord {
        JobRecord::new(
            "a1".into(),
            "mirror".into(),
            false,
            json!({"from": "x"}),
            10,
        )
    }

    #[test]
    fn a_new_record_waits() {
        assert_eq!(record().state, JobState::Waiting);
        assert_eq!(record().started, None);
    }

    #[test]
    fn running_and_ending_set_the_times() {
        let mut job = record();
        job.change_to(JobState::Running, 20).expect("run");
        job.change_to(JobState::Done, 30).expect("done");
        assert_eq!(job.started, Some(20));
        assert_eq!(job.ended, Some(30));
    }

    #[test]
    fn a_refused_change_gives_ky2233_and_keeps_the_state() {
        let mut job = record();
        let text = job
            .change_to(JobState::Done, 20)
            .expect_err("refused")
            .to_string();
        assert!(text.contains("KY2233"), "{text}");
        assert_eq!(job.state, JobState::Waiting);
    }

    #[test]
    fn waiting_again_clears_the_end_time() {
        let mut job = record();
        job.change_to(JobState::Running, 20).expect("run");
        job.change_to(JobState::Interrupted, 30)
            .expect("interrupted");
        job.change_to(JobState::Waiting, 40).expect("waiting");
        assert_eq!(job.ended, None);
    }

    #[test]
    fn a_record_reads_back_from_its_value() {
        let mut job = record();
        job.change_to(JobState::Running, 20).expect("run");
        assert_eq!(JobRecord::from_value(&job.to_value()), Some(job));
    }

    #[test]
    fn a_value_without_a_state_is_no_record() {
        assert_eq!(
            JobRecord::from_value(&json!({"id": "a1", "job": "mirror"})),
            None
        );
    }
}
