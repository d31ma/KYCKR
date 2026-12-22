use crate::settings::JobSettings;
use kyckr_files::settings::{NumberRule, SettingFailure, SwitchSetting, WholeNumber};
use serde_json::Value;
use yckr_core::failure::Failure;

#[derive(Clone, Copy)]
pub struct JobLimits {
    pub most_seconds: u64,
    pub most_at_once: u64,
    pub most_waiting: u64,
    pub restart: bool,
}

impl JobLimits {
    const MARKER: &'static str = "@Job";
    const RESTART_POINTER: &'static str = "/restart";
    const RESTART_PROPERTY: &'static str = "@Job restart";
    pub const MOST_SECONDS: NumberRule = NumberRule {
        pointer: "/mostseconds",
        property: "@Job mostseconds",
        smallest: 1,
        largest: 604_800,
        default: 0,
        code: JobSettings::CODE,
    };
    pub const MOST_AT_ONCE: NumberRule = NumberRule {
        pointer: "/mostatonce",
        property: "@Job mostatonce",
        smallest: 1,
        largest: 64,
        default: 1,
        code: JobSettings::CODE,
    };
    pub const MOST_WAITING: NumberRule = NumberRule {
        pointer: "/mostwaiting",
        property: "@Job mostwaiting",
        smallest: 1,
        largest: 10_000,
        default: 100,
        code: JobSettings::CODE,
    };

    pub fn from_marker(marker: &Value) -> Result<Self, Failure> {
        Self::require_most_seconds(marker)?;
        Ok(Self {
            most_seconds: WholeNumber::read(marker, &Self::MOST_SECONDS)?,
            most_at_once: WholeNumber::read(marker, &Self::MOST_AT_ONCE)?,
            most_waiting: WholeNumber::read(marker, &Self::MOST_WAITING)?,
            restart: Self::restart_switch().read(marker)?,
        })
    }

    #[must_use]
    pub fn has_room(&self, waiting: usize, running: usize) -> bool {
        let free = u64::from(Self::as_number(running) < self.most_at_once);
        Self::as_number(waiting) < self.most_waiting.max(free)
    }

    fn as_number(count: usize) -> u64 {
        u64::try_from(count).unwrap_or(u64::MAX)
    }

    fn require_most_seconds(marker: &Value) -> Result<(), Failure> {
        if marker.pointer(Self::MOST_SECONDS.pointer).is_some() {
            return Ok(());
        }
        Err(SettingFailure::build(
            JobSettings::CODE,
            Self::MOST_SECONDS.property,
            &format!("is required: {} needs a longest time.", Self::MARKER),
        ))
    }

    fn restart_switch() -> SwitchSetting {
        SwitchSetting {
            pointer: Self::RESTART_POINTER.to_owned(),
            property: Self::RESTART_PROPERTY.to_owned(),
            code: JobSettings::CODE,
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobLimits;
    use serde_json::{Value, json};

    fn refused(marker: &Value, property: &str) {
        let text = JobLimits::from_marker(marker)
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("KY2230"), "{text}");
        assert!(text.contains(property), "{text}");
    }

    #[test]
    fn a_full_marker_is_read() {
        let limits = JobLimits::from_marker(&json!({
            "mostseconds": 86_400, "mostatonce": 2, "mostwaiting": 100, "restart": true
        }))
        .expect("limits");
        assert_eq!(limits.most_seconds, 86_400);
        assert_eq!(limits.most_at_once, 2);
        assert_eq!(limits.most_waiting, 100);
        assert!(limits.restart);
    }

    #[test]
    fn only_the_longest_time_is_required() {
        let limits = JobLimits::from_marker(&json!({ "mostseconds": 60 })).expect("limits");
        assert_eq!(limits.most_at_once, 1);
        assert_eq!(limits.most_waiting, 100);
        assert!(!limits.restart);
    }

    #[test]
    fn a_job_without_a_longest_time_is_refused() {
        refused(&json!({ "mostatonce": 2 }), "@Job mostseconds");
    }

    #[test]
    fn limits_out_of_range_are_refused() {
        refused(&json!({ "mostseconds": 0 }), "@Job mostseconds");
        refused(&json!({ "mostseconds": 604_801 }), "@Job mostseconds");
        refused(
            &json!({ "mostseconds": 1, "mostatonce": 0 }),
            "@Job mostatonce",
        );
        refused(
            &json!({ "mostseconds": 1, "mostwaiting": 10_001 }),
            "@Job mostwaiting",
        );
        refused(
            &json!({ "mostseconds": 1, "restart": "yes" }),
            "@Job restart",
        );
    }

    #[test]
    fn waiting_jobs_stop_at_the_most_waiting() {
        let limits =
            JobLimits::from_marker(&json!({ "mostseconds": 1, "mostwaiting": 2 })).expect("limits");
        assert!(limits.has_room(1, 1));
        assert!(!limits.has_room(2, 1));
        assert!(!limits.has_room(2, 0));
    }

    #[test]
    fn a_job_without_a_queue_has_room_only_while_a_place_is_free() {
        let mut limits = JobLimits::from_marker(&json!({ "mostseconds": 1 })).expect("limits");
        limits.most_waiting = 0;
        assert!(limits.has_room(0, 0));
        assert!(!limits.has_room(1, 0));
        assert!(!limits.has_room(0, 1));
    }
}
