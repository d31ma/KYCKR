use crate::handler::HandlerSource;
use axum::http::HeaderMap;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

pub(in crate::server) struct RouteRequest<'a> {
    pub parameters: &'a BTreeMap<String, String>,
    pub query: Option<&'a str>,
    pub headers: &'a HeaderMap,
    pub body: &'a [u8],
    pub identity: Option<&'a Value>,
    pub body_file: Option<&'a Path>,
    pub jobs: &'a BTreeMap<String, Value>,
    pub extension: &'a str,
}

impl RouteRequest<'_> {
    pub(in crate::server) fn extension(source: &HandlerSource) -> &str {
        Path::new(source.relative_path())
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
    }
}
