use super::{HostTrialList, HostTrials, RuntimeHostEntry, RuntimeHosts};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) struct HostTrial {
    runtime: Arc<RuntimeHosts>,
    group: String,
    request_id: String,
    proxy: String,
    key: [u8; 32],
    list: Arc<HostTrialList>,
}

impl HostTrial {
    const SECRET_BYTES: usize = 32;
    const USER: &'static str = "trial";
    const BASIC: &'static str = "Basic ";
    const SCHEME: &'static str = "http://";
    const WRONG_COMMAND: &'static str = "a trial names a group, a host and a port";
    const OTHER_GROUP: &'static str = "the method is not marked for this group";

    pub(crate) fn begin(
        runtime: &Arc<RuntimeHosts>,
        group: &str,
        guard: &str,
        request_id: &str,
    ) -> Option<Self> {
        let secret = Self::secret()?;
        let credential = format!("{}:{secret}", Self::USER);
        let header = format!("{}{}", Self::BASIC, STANDARD.encode(&credential));
        let key = HostTrials::key(&header);
        Some(Self {
            runtime: Arc::clone(runtime),
            group: group.to_owned(),
            request_id: request_id.to_owned(),
            proxy: format!("{}{credential}@{guard}", Self::SCHEME),
            key,
            list: runtime.begin_trial(key),
        })
    }

    pub(crate) fn answer(&self, command: &Value) -> Value {
        match self.opened(command) {
            Ok(()) => json!({ "proxy": self.proxy }),
            Err(reason) => json!({ "refused": reason }),
        }
    }

    fn opened(&self, command: &Value) -> Result<(), &'static str> {
        let entry = Self::entry(command).ok_or(Self::WRONG_COMMAND)?;
        self.checked_group(command)?;
        self.runtime.try_host(&self.list, entry, &self.request_id)
    }

    fn checked_group(&self, command: &Value) -> Result<(), &'static str> {
        let asked = command.get("group").and_then(Value::as_str);
        let named = [Some(self.group.as_str()), Some(self.runtime.group_name())];
        named
            .iter()
            .all(|group| *group == asked)
            .then_some(())
            .ok_or(Self::OTHER_GROUP)
    }

    fn entry(command: &Value) -> Option<RuntimeHostEntry> {
        let host = command.get("host").and_then(Value::as_str)?;
        let port = command.get("port").and_then(Value::as_u64)?;
        let local = command.get("local").and_then(Value::as_bool)?;
        let port = u16::try_from(port).ok()?;
        Some(RuntimeHostEntry::with_mark(host, port, local))
    }

    fn secret() -> Option<String> {
        let mut bytes = [0_u8; Self::SECRET_BYTES];
        getrandom::fill(&mut bytes).ok()?;
        Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl Drop for HostTrial {
    fn drop(&mut self) {
        self.runtime.end_trial(&self.key);
    }
}
