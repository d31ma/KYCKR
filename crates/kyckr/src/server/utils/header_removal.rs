use axum::http::{HeaderMap, HeaderName};

pub(in crate::server) struct HeaderRemoval;

impl HeaderRemoval {
    pub(in crate::server) fn remove_named(headers: &mut HeaderMap, removed: fn(&str) -> bool) {
        let names = Self::names(headers, removed);
        Self::remove_all(headers, &names);
    }

    fn names(headers: &HeaderMap, removed: fn(&str) -> bool) -> Vec<HeaderName> {
        headers
            .keys()
            .filter(|name| removed(name.as_str()))
            .cloned()
            .collect()
    }

    fn remove_all(headers: &mut HeaderMap, names: &[HeaderName]) {
        for name in names {
            headers.remove(name);
        }
    }
}
