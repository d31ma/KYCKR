use super::{FileRequest, Validators};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Conditions;

impl Conditions {
    #[must_use]
    pub fn not_modified(request: &FileRequest, validators: &Validators) -> bool {
        request.if_none_match.as_deref().map_or_else(
            || Self::older_than_date(request.if_modified_since.as_deref(), validators),
            |tags| Self::tag_matches(tags, &validators.etag),
        )
    }

    #[must_use]
    pub fn range_allowed(request: &FileRequest, validators: &Validators) -> bool {
        request
            .if_range
            .as_deref()
            .is_none_or(|value| Self::same_version(value, validators))
    }

    fn tag_matches(tags: &str, etag: &str) -> bool {
        tags.split(',')
            .map(|tag| tag.trim().trim_start_matches("W/"))
            .any(|tag| ["*", etag].contains(&tag))
    }

    fn older_than_date(date: Option<&str>, validators: &Validators) -> bool {
        date.and_then(Self::seconds)
            .is_some_and(|since| validators.modified_seconds <= since)
    }

    fn seconds(text: &str) -> Option<u64> {
        httpdate::parse_http_date(text)
            .ok()
            .and_then(|time: SystemTime| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
    }

    fn same_version(value: &str, validators: &Validators) -> bool {
        value == validators.etag || value == validators.last_modified
    }
}
