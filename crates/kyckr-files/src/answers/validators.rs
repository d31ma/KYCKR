use super::OpenedFile;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validators {
    pub etag: String,
    pub last_modified: String,
    pub modified_seconds: u64,
}

impl Validators {
    #[must_use]
    pub fn of(opened: &OpenedFile) -> Self {
        Self::from_parts(opened.length, opened.modified)
    }

    #[must_use]
    pub fn from_parts(length: u64, modified: Duration) -> Self {
        let seconds = modified.as_secs();
        Self {
            etag: format!("\"{length:x}-{seconds:x}-{:x}\"", modified.subsec_nanos()),
            last_modified: httpdate::fmt_http_date(
                SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
            ),
            modified_seconds: seconds,
        }
    }
}
