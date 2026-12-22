use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuntimeHostEntry {
    host: String,
    port: u16,
    local: bool,
}

impl RuntimeHostEntry {
    const TRAILING_DOT: char = '.';

    #[must_use]
    pub fn new(host: &str, port: u16) -> Self {
        Self::with_mark(host, port, false)
    }

    #[must_use]
    pub fn local(host: &str, port: u16) -> Self {
        Self::with_mark(host, port, true)
    }

    #[must_use]
    pub fn with_mark(host: &str, port: u16, local: bool) -> Self {
        Self {
            host: Self::normal_host(host),
            port,
            local,
        }
    }

    #[must_use]
    pub fn normal_host(host: &str) -> String {
        host.strip_suffix(Self::TRAILING_DOT)
            .unwrap_or(host)
            .to_ascii_lowercase()
    }

    pub(super) fn host(&self) -> &str {
        &self.host
    }

    pub(super) const fn port(&self) -> u16 {
        self.port
    }

    pub(super) const fn is_local(&self) -> bool {
        self.local
    }

    pub(super) fn key(&self) -> (String, u16) {
        (self.host.clone(), self.port)
    }

    pub(super) fn to_value(&self) -> Value {
        Value::Array(vec![
            Value::from(self.host.as_str()),
            Value::from(self.port),
            Value::Bool(self.local),
        ])
    }
}
