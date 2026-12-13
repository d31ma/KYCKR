use super::{Drained, HandlerCallLabel};

pub(super) struct WarmStderrState {
    window: Drained,
    answered: Option<HandlerCallLabel>,
}

impl WarmStderrState {
    pub(super) const fn new() -> Self {
        Self {
            window: Self::empty(),
            answered: None,
        }
    }

    pub(super) fn keep(
        &mut self,
        chunk: &[u8],
        limit: usize,
    ) -> Option<(HandlerCallLabel, Drained)> {
        self.window.keep(chunk, limit);
        let answered = self.answered.clone()?;
        let lines = self.complete_lines();
        Some((answered, lines))
    }

    pub(super) fn take(&mut self) -> Drained {
        std::mem::replace(&mut self.window, Self::empty())
    }

    pub(super) fn take_after(&mut self, label: &HandlerCallLabel) -> Drained {
        self.answered = Some(label.clone());
        self.take()
    }

    pub(super) fn begin(&mut self) -> Option<(HandlerCallLabel, Drained)> {
        let leftover = self.take();
        self.answered.take().map(|label| (label, leftover))
    }

    fn complete_lines(&mut self) -> Drained {
        let end = self
            .window
            .bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |last| last + 1);
        let rest = self.window.bytes.split_off(end);
        let lines = std::mem::replace(&mut self.window.bytes, rest);
        Drained {
            bytes: lines,
            overflow: std::mem::take(&mut self.window.overflow),
            read_error: false,
        }
    }

    const fn empty() -> Drained {
        Drained {
            bytes: Vec::new(),
            overflow: false,
            read_error: false,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{HandlerCallLabel, WarmStderrState};

    fn label() -> HandlerCallLabel {
        HandlerCallLabel {
            request_id: String::from("request-1"),
            route: String::from("/late"),
            handler: String::from("server/controllers/LateController.js"),
            log_level: crate::handler::process::HandlerLogLevel::Info,
        }
    }

    #[test]
    fn stderr_before_any_answer_waits_for_the_request_that_takes_it() {
        let mut state = WarmStderrState::new();
        assert!(state.keep(b"early\n", 1024).is_none());
        assert_eq!(state.take().bytes, b"early\n");
    }

    #[test]
    fn complete_lines_after_an_answer_are_given_back_with_that_answer_label() {
        let mut state = WarmStderrState::new();
        let _answered = state.take_after(&label());
        let late = state.keep(b"{\"event\":\"yon.log\"}\npart", 1024);
        let (late_label, lines) = late.expect("late lines");
        assert_eq!(late_label, label());
        assert_eq!(lines.bytes, b"{\"event\":\"yon.log\"}\n");
        let rest = state.keep(b"ial\n", 1024).expect("the rest of the line");
        assert_eq!(rest.1.bytes, b"partial\n");
    }

    #[test]
    fn a_new_request_gives_back_what_is_left_with_the_earlier_label() {
        let mut state = WarmStderrState::new();
        let _answered = state.take_after(&label());
        let _partial = state.keep(b"no newline yet", 1024);
        let (left_label, leftover) = state.begin().expect("leftover");
        assert_eq!(left_label, label());
        assert_eq!(leftover.bytes, b"no newline yet");
        assert!(state.keep(b"next request\n", 1024).is_none());
    }
}
