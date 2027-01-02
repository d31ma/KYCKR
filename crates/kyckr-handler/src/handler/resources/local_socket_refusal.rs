#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LocalSocketRefusal {
    Undeclared,
    Unanswered,
    TooLong,
    TimedOut,
}

impl LocalSocketRefusal {
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Undeclared => "undeclared",
            Self::Unanswered => "unanswered",
            Self::TooLong => "tooLong",
            Self::TimedOut => "timedOut",
        }
    }
}
