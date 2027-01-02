mod local_socket;
mod local_socket_failure;
mod local_socket_file;
mod local_socket_path;
#[cfg(test)]
mod local_sockets_tests;

pub use local_socket::LocalSocket;
use local_socket_failure::LocalSocketFailure;
use local_socket_file::LocalSocketFile;
use local_socket_path::LocalSocketPath;

use crate::Failure;
use crate::handler::YonIsolationPolicy;
use serde_json::{Map, Value, json};
use std::borrow::Cow;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalSockets {
    declared: Option<LocalSocket>,
}

impl LocalSockets {
    const POINTER: &'static str = "/yon/outgoing/sockets";
    const MOST: usize = 1;
    const NOT_OBJECT: &'static str = "must be an object of named sockets";
    const TOO_MANY: &'static str = "must have at most one socket";
    const FIRECRACKER: &'static str =
        "cannot be used when handlers.isolation.mode is 'firecracker'";

    pub(crate) fn from_document(document: &Value) -> Result<Self, Failure> {
        document
            .pointer(Self::POINTER)
            .map_or_else(|| Ok(Self::default()), Self::parse)
    }

    pub(crate) fn allowed_in(self, isolation: &YonIsolationPolicy) -> Result<Self, Failure> {
        let firecracker = matches!(isolation, YonIsolationPolicy::Firecracker(_));
        if [self.declared.is_some(), firecracker] == [true, true] {
            return Err(LocalSocketFailure::declaration(Self::FIRECRACKER));
        }
        Ok(self)
    }

    pub fn find(&self, name: &str) -> Result<&LocalSocket, Failure> {
        self.declared
            .as_ref()
            .filter(|socket| socket.name() == name)
            .ok_or_else(|| LocalSocketFailure::undeclared(name))
    }

    pub(in crate::handler) fn has_socket(&self) -> bool {
        self.declared.is_some()
    }

    pub(crate) fn without_paths(json: &str) -> Cow<'_, str> {
        Self::names_only(json).map_or(Cow::Borrowed(json), Cow::Owned)
    }

    fn parse(value: &Value) -> Result<Self, Failure> {
        let entries = value
            .as_object()
            .ok_or_else(|| LocalSocketFailure::declaration(Self::NOT_OBJECT))?;
        Self::check_count(entries)?;
        let declared = entries
            .iter()
            .next()
            .map(|(name, entry)| LocalSocket::parse(name, entry))
            .transpose()?;
        Ok(Self { declared })
    }

    fn check_count(entries: &Map<String, Value>) -> Result<(), Failure> {
        if entries.len() > Self::MOST {
            return Err(LocalSocketFailure::declaration(Self::TOO_MANY));
        }
        Ok(())
    }

    fn names_only(json: &str) -> Option<String> {
        let mut document = serde_json::from_str::<Value>(json).ok()?;
        let sockets = document.pointer_mut(Self::POINTER)?;
        *sockets = Self::names_of(sockets);
        Some(document.to_string())
    }

    fn names_of(sockets: &Value) -> Value {
        let names = sockets.as_object().into_iter().flat_map(Map::keys);
        names.map(|name| (name.clone(), json!({}))).collect()
    }
}
