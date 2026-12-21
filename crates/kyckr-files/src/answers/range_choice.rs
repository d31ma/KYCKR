#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeChoice {
    Full,
    Part { start: u64, end: u64 },
    Outside,
}
