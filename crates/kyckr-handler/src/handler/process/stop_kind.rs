#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::handler) enum StopKind {
    Interrupt,
    #[cfg(unix)]
    Terminate,
}
