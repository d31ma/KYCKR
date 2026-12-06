#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeProbeState {
    Ready,
    Missing,
    Incomplete,
    Stopped,
}
