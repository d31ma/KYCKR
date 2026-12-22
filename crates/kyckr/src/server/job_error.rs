use kyckr_handler::JobOutcome;
use serde_json::Value;
use yckr_contracts::{HandlerBodyEncoding, HandlerResponse};

pub(in crate::server) struct JobError;

impl JobError {
    const ERROR_FIELD: &'static str = "error";
    const CRASHED: &'static str = "The job's process ended with an error.";
    const TOO_LONG: &'static str = "The job passed its longest time.";
    const STOPPED: &'static str = "The job was stopped.";

    pub(in crate::server) fn text(outcome: &JobOutcome) -> String {
        Self::described(outcome)
    }

    fn described(outcome: &JobOutcome) -> String {
        match outcome {
            JobOutcome::Finished(response) => Self::answered(response),
            JobOutcome::Failed(_) => String::from(Self::CRASHED),
            JobOutcome::TimedOut => String::from(Self::TOO_LONG),
            JobOutcome::Stopped => String::from(Self::STOPPED),
        }
    }

    fn answered(response: &HandlerResponse) -> String {
        Self::thrown(response)
            .or_else(|| Self::body_error(response))
            .unwrap_or_else(|| format!("The job answered with status {}.", response.status))
    }

    fn thrown(response: &HandlerResponse) -> Option<String> {
        response.error.as_ref().map(|error| error.message.clone())
    }

    fn body_error(response: &HandlerResponse) -> Option<String> {
        let body = response.body.as_ref()?;
        let text = Some(&body.data).filter(|_| body.encoding == HandlerBodyEncoding::Utf8)?;
        let value = serde_json::from_str::<Value>(text).ok()?;
        value.get(Self::ERROR_FIELD)?.as_str().map(str::to_owned)
    }
}
