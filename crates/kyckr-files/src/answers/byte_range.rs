use super::RangeChoice;
use std::num::ParseIntError;

pub struct ByteRange;

impl ByteRange {
    const UNIT: &'static str = "bytes=";

    #[must_use]
    pub fn choose(header: Option<&str>, length: u64) -> RangeChoice {
        header
            .and_then(|text| text.trim().strip_prefix(Self::UNIT))
            .and_then(Self::single)
            .and_then(|(first, last)| Self::bounds(first, last))
            .map(|bounds| Self::absolute(bounds, length))
            .map_or(RangeChoice::Full, |bounds| Self::fit(bounds, length))
    }

    fn single(spec: &str) -> Option<(&str, &str)> {
        if spec.contains([',', '+']) {
            return None;
        }
        spec.split_once('-')
            .map(|(first, last)| (first.trim(), last.trim()))
    }

    fn bounds(first: &str, last: &str) -> Option<(Option<u64>, Option<u64>)> {
        let start = Self::number(first).ok()?;
        let end = Self::number(last).ok()?;
        Self::check_order(start, end)
    }

    fn number(text: &str) -> Result<Option<u64>, ParseIntError> {
        (!text.is_empty()).then(|| text.parse()).transpose()
    }

    fn check_order(start: Option<u64>, end: Option<u64>) -> Option<(Option<u64>, Option<u64>)> {
        match (start, end) {
            (None, None) => None,
            (Some(first), Some(last)) if last < first => None,
            bounds => Some(bounds),
        }
    }

    fn absolute(bounds: (Option<u64>, Option<u64>), length: u64) -> (u64, u64) {
        match bounds {
            (Some(start), end) => (start, end.unwrap_or(u64::MAX)),
            (None, Some(suffix)) => (length.saturating_sub(suffix), u64::MAX),
            (None, None) => (u64::MAX, u64::MAX),
        }
    }

    fn fit((start, end): (u64, u64), length: u64) -> RangeChoice {
        if start >= length {
            return RangeChoice::Outside;
        }
        RangeChoice::Part {
            start,
            end: end.min(length - 1),
        }
    }
}
