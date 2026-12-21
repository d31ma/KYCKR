#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    Waiting,
    Running,
    Done,
    Failed,
    Stopped,
    Interrupted,
}

impl JobState {
    const ALL: [Self; 6] = [
        Self::Waiting,
        Self::Running,
        Self::Done,
        Self::Failed,
        Self::Stopped,
        Self::Interrupted,
    ];
    const NAMES: [&'static str; 6] = [
        "waiting",
        "running",
        "done",
        "failed",
        "stopped",
        "interrupted",
    ];
    const FINISHED: [Self; 4] = [Self::Done, Self::Failed, Self::Stopped, Self::Interrupted];
    const ALLOWED: [(Self, Self); 7] = [
        (Self::Waiting, Self::Running),
        (Self::Waiting, Self::Stopped),
        (Self::Running, Self::Done),
        (Self::Running, Self::Failed),
        (Self::Running, Self::Stopped),
        (Self::Running, Self::Interrupted),
        (Self::Interrupted, Self::Waiting),
    ];

    #[must_use]
    pub fn can_change_to(self, next: Self) -> bool {
        Self::ALLOWED.contains(&(self, next))
    }

    #[must_use]
    pub fn is_finished(self) -> bool {
        Self::FINISHED.contains(&self)
    }

    #[must_use]
    pub fn text(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Self::find(text)
    }

    fn find(text: &str) -> Option<Self> {
        for state in Self::ALL {
            if state.text() == text {
                return Some(state);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::JobState;

    #[test]
    fn a_waiting_job_may_run_or_stop() {
        assert!(JobState::Waiting.can_change_to(JobState::Running));
        assert!(JobState::Waiting.can_change_to(JobState::Stopped));
    }

    #[test]
    fn a_running_job_may_end_in_four_ways() {
        assert!(JobState::Running.can_change_to(JobState::Done));
        assert!(JobState::Running.can_change_to(JobState::Failed));
        assert!(JobState::Running.can_change_to(JobState::Stopped));
        assert!(JobState::Running.can_change_to(JobState::Interrupted));
    }

    #[test]
    fn an_interrupted_job_may_wait_again() {
        assert!(JobState::Interrupted.can_change_to(JobState::Waiting));
    }

    #[test]
    fn a_finished_job_never_runs_again() {
        assert!(!JobState::Done.can_change_to(JobState::Running));
        assert!(!JobState::Failed.can_change_to(JobState::Waiting));
        assert!(!JobState::Stopped.can_change_to(JobState::Running));
        assert!(!JobState::Interrupted.can_change_to(JobState::Running));
    }

    #[test]
    fn a_waiting_job_cannot_end_without_running() {
        assert!(!JobState::Waiting.can_change_to(JobState::Done));
        assert!(!JobState::Waiting.can_change_to(JobState::Failed));
        assert!(!JobState::Waiting.can_change_to(JobState::Interrupted));
    }

    #[test]
    fn a_state_does_not_change_to_itself() {
        assert!(!JobState::Waiting.can_change_to(JobState::Waiting));
        assert!(!JobState::Running.can_change_to(JobState::Running));
    }

    #[test]
    fn every_state_reads_back_from_its_text() {
        assert_eq!(JobState::from_text("waiting"), Some(JobState::Waiting));
        assert_eq!(JobState::from_text("running"), Some(JobState::Running));
        assert_eq!(JobState::from_text("done"), Some(JobState::Done));
        assert_eq!(JobState::from_text("failed"), Some(JobState::Failed));
        assert_eq!(JobState::from_text("stopped"), Some(JobState::Stopped));
        assert_eq!(
            JobState::from_text("interrupted"),
            Some(JobState::Interrupted)
        );
    }

    #[test]
    fn an_unknown_text_is_no_state() {
        assert_eq!(JobState::from_text("paused"), None);
    }
}
