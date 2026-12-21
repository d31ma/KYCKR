use crate::Failure;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::server) enum HandlerStreamEnd {
    Finished,
    Resumable,
    Failed,
}

impl HandlerStreamEnd {
    const RESUMABLE_CODES: [&'static str; 2] = ["KY2110", "KY2121"];

    pub(in crate::server) fn from_outcome(
        failure: Option<&Failure>,
        elapsed: Duration,
        handler_time: Duration,
    ) -> Self {
        failure.map_or_else(
            || Self::from_time(elapsed, handler_time),
            Self::from_failure,
        )
    }

    fn from_time(elapsed: Duration, handler_time: Duration) -> Self {
        if elapsed >= handler_time {
            return Self::Resumable;
        }
        Self::Finished
    }

    fn from_failure(failure: &Failure) -> Self {
        if failure
            .diagnostics()
            .iter()
            .any(|diagnostic| Self::is_resumable(&diagnostic.code.to_string()))
        {
            return Self::Resumable;
        }
        Self::Failed
    }

    fn is_resumable(code: &str) -> bool {
        Self::RESUMABLE_CODES.contains(&code)
    }
}

#[cfg(test)]
mod tests {
    use super::HandlerStreamEnd;
    use crate::Failure;
    use crate::KyckrCode;
    use std::time::Duration;
    use yckr_core::failure::diagnostic;

    fn failure(number: u16) -> Failure {
        Failure::one(diagnostic(KyckrCode::from_number(number), "x", None, None))
    }

    #[test]
    fn a_stream_that_ends_before_its_time_is_finished() {
        let end =
            HandlerStreamEnd::from_outcome(None, Duration::from_millis(10), Duration::from_secs(1));
        assert_eq!(end, HandlerStreamEnd::Finished);
    }

    #[test]
    fn a_stream_that_ends_at_its_time_is_resumable() {
        let end =
            HandlerStreamEnd::from_outcome(None, Duration::from_secs(1), Duration::from_secs(1));
        assert_eq!(end, HandlerStreamEnd::Resumable);
    }

    #[test]
    fn the_deadline_failure_is_resumable() {
        let end = HandlerStreamEnd::from_outcome(
            Some(&failure(2110)),
            Duration::ZERO,
            Duration::from_secs(1),
        );
        assert_eq!(end, HandlerStreamEnd::Resumable);
    }

    #[test]
    fn the_connection_limit_failure_is_resumable() {
        let end = HandlerStreamEnd::from_outcome(
            Some(&failure(2121)),
            Duration::ZERO,
            Duration::from_secs(1),
        );
        assert_eq!(end, HandlerStreamEnd::Resumable);
    }

    #[test]
    fn another_failure_is_failed() {
        let end = HandlerStreamEnd::from_outcome(
            Some(&failure(2107)),
            Duration::ZERO,
            Duration::from_secs(1),
        );
        assert_eq!(end, HandlerStreamEnd::Failed);
    }
}
