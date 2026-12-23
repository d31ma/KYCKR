use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use yckr_core::sorted_json::SortedJson;

#[derive(Debug, Default)]
pub(super) struct EgressRefusalReport {
    written: Mutex<HashMap<String, Instant>>,
}

impl EgressRefusalReport {
    pub(super) const NOT_LISTED: &'static str = "not_listed";
    pub(super) const PRIVATE_ADDRESS: &'static str = "private_address";
    pub(super) const CLEAR_TEXT: &'static str = "clear_text";
    pub(super) const MOST_HOSTS: usize = 256;
    const EVENT: &'static str = "handler.egress_refused";
    const OTHER_HOSTS: &'static str = "(other hosts)";
    const QUIET_TIME: Duration = Duration::from_mins(1);
    const LONGEST_HOST: usize = 253;
    const CUT_MARK: &'static str = "...";

    pub(super) fn note(&self, host: &str, port: u16, reason: &str) {
        let line = self.line(host, port, reason, Instant::now());
        let _written = line.map(|line| writeln!(std::io::stderr(), "{line}"));
    }

    pub(super) fn line(&self, host: &str, port: u16, reason: &str, now: Instant) -> Option<String> {
        let name = self.name_to_write(Self::shown(host), now);
        name.map(|name| Self::text(&name, port, reason))
    }

    fn text(host: &str, port: u16, reason: &str) -> String {
        SortedJson::text(&serde_json::json!({
            "event": Self::EVENT,
            "host": host,
            "port": port,
            "reason": reason,
        }))
    }

    fn name_to_write(&self, host: String, now: Instant) -> Option<String> {
        let mut written = self.written.lock().ok()?;
        written.retain(|_, time| now.saturating_duration_since(*time) < Self::QUIET_TIME);
        let name = Self::name_within_limit(&written, host);
        let is_new = !written.contains_key(&name);
        is_new.then(|| {
            written.insert(name.clone(), now);
            name
        })
    }

    fn name_within_limit(written: &HashMap<String, Instant>, host: String) -> String {
        let has_place = [
            written.len() < Self::MOST_HOSTS,
            written.contains_key(&host),
        ];
        if has_place.contains(&true) {
            return host;
        }
        String::from(Self::OTHER_HOSTS)
    }

    fn shown(host: &str) -> String {
        let name = Self::without_secrets(host);
        let kept: String = name.chars().take(Self::LONGEST_HOST).collect();
        format!("{}{}", kept.escape_default(), Self::cut_mark(name, &kept))
    }

    fn without_secrets(host: &str) -> &str {
        let authority = host.split(['?', '#']).next().unwrap_or_default();
        authority.rsplit('@').next().unwrap_or_default()
    }

    fn cut_mark(name: &str, kept: &str) -> &'static str {
        if name.len() > kept.len() {
            return Self::CUT_MARK;
        }
        ""
    }
}
