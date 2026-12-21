use crate::Failure;
use yckr_contracts::HandlerResponse;

#[derive(Debug)]
pub enum JobOutcome {
    Finished(HandlerResponse),
    Failed(Failure),
    Stopped,
    TimedOut,
}

impl JobOutcome {
    pub(super) fn of(result: Result<HandlerResponse, Failure>, stopped: bool, late: bool) -> Self {
        Self::from_signals(stopped, late).unwrap_or_else(|| Self::from_result(result))
    }

    const fn from_signals(stopped: bool, late: bool) -> Option<Self> {
        match (stopped, late) {
            (true, _) => Some(Self::Stopped),
            (false, true) => Some(Self::TimedOut),
            (false, false) => None,
        }
    }

    fn from_result(result: Result<HandlerResponse, Failure>) -> Self {
        match result {
            Ok(response) => Self::Finished(response),
            Err(failure) => Self::Failed(failure),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::JobOutcome;
    use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerResponse};

    fn answer() -> Result<HandlerResponse, crate::Failure> {
        Ok(HandlerResponse::success(
            "job-1",
            200,
            HandlerHeaders::default(),
            HandlerBody {
                encoding: HandlerBodyEncoding::Utf8,
                data: String::new(),
            },
        ))
    }

    #[test]
    fn a_stop_wins_over_the_longest_time_and_the_answer() {
        assert!(matches!(
            JobOutcome::of(answer(), true, true),
            JobOutcome::Stopped
        ));
    }

    #[test]
    fn the_longest_time_wins_over_the_answer() {
        assert!(matches!(
            JobOutcome::of(answer(), false, true),
            JobOutcome::TimedOut
        ));
    }

    #[test]
    fn an_answer_in_time_is_finished() {
        assert!(matches!(
            JobOutcome::of(answer(), false, false),
            JobOutcome::Finished(_)
        ));
    }
}
