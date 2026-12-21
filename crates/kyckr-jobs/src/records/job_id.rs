use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct JobId;

impl JobId {
    #[must_use]
    pub fn next() -> String {
        format!(
            "{:x}-{:x}-{:x}",
            Self::seconds(),
            process::id(),
            Self::counter().fetch_add(1, Ordering::Relaxed)
        )
    }

    #[must_use]
    pub fn seconds() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs())
    }

    fn counter() -> &'static AtomicU64 {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        &COUNTER
    }
}

#[cfg(test)]
mod tests {
    use super::JobId;

    #[test]
    fn two_ids_are_different() {
        assert_ne!(JobId::next(), JobId::next());
    }

    #[test]
    fn an_id_is_safe_as_a_file_name() {
        let id = JobId::next();
        assert!(
            id.chars()
                .all(|letter| letter.is_ascii_hexdigit() || letter == '-')
        );
    }
}
