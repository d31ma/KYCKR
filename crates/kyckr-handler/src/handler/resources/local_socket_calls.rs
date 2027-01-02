use super::ResourceAccess;
#[cfg(unix)]
use super::local_socket_exchange::LocalSocketExchange;
use super::local_socket_refusal::LocalSocketRefusal;
use crate::handler::LocalSockets;
use serde_json::{Value, json};
use std::path::Path;
use tokio::time::{Instant, timeout_at};
use yckr_core::sorted_json::SortedJson;

#[derive(Clone)]
pub(in crate::handler) struct LocalSocketCalls {
    sockets: LocalSockets,
    request_id: String,
    deadline: Instant,
}

impl LocalSocketCalls {
    const NAME: &'static str = "name";
    const LINE: &'static str = "line";
    const LINE_BREAKS: [char; 2] = ['\n', '\r'];
    const FAILED_EVENT: &'static str = "handler.local_socket_failed";
    const LOGGED_NAME: usize = 32;

    pub(in crate::handler) fn new(
        sockets: LocalSockets,
        request_id: String,
        deadline: Instant,
    ) -> Self {
        Self {
            sockets,
            request_id,
            deadline,
        }
    }

    pub(super) fn has_socket(&self) -> bool {
        self.sockets.has_socket()
    }

    pub(super) async fn answer(&self, command: &Value) -> Option<Value> {
        let name = Self::text(command, Self::NAME)?;
        let line = Self::text(command, Self::LINE).filter(|line| Self::is_one_line(line))?;
        let reply = self.reply_in_time(name, line).await;
        Some(self.answer_of(name, reply))
    }

    async fn reply_in_time(&self, name: &str, line: &str) -> Result<Value, LocalSocketRefusal> {
        timeout_at(self.deadline, self.reply(name, line))
            .await
            .unwrap_or(Err(LocalSocketRefusal::TimedOut))
    }

    async fn reply(&self, name: &str, line: &str) -> Result<Value, LocalSocketRefusal> {
        let socket = self
            .sockets
            .find(name)
            .map_err(|_| LocalSocketRefusal::Undeclared)?;
        let path = socket
            .checked_path()
            .map_err(|_| LocalSocketRefusal::Unanswered)?;
        let reply = Self::exchange(path, line).await?;
        Self::fitting(json!({ "line": reply }))
    }

    #[cfg(unix)]
    async fn exchange(path: &Path, line: &str) -> Result<String, LocalSocketRefusal> {
        LocalSocketExchange::run(path, line).await
    }

    #[cfg(not(unix))]
    fn exchange(
        _path: &Path,
        _line: &str,
    ) -> std::future::Ready<Result<String, LocalSocketRefusal>> {
        std::future::ready(Err(LocalSocketRefusal::Unanswered))
    }

    fn fitting(answer: Value) -> Result<Value, LocalSocketRefusal> {
        if SortedJson::text(&answer).len() > ResourceAccess::MAX_BYTES {
            return Err(LocalSocketRefusal::TooLong);
        }
        Ok(answer)
    }

    fn answer_of(&self, name: &str, reply: Result<Value, LocalSocketRefusal>) -> Value {
        reply.unwrap_or_else(|refusal| self.refused(name, refusal))
    }

    fn refused(&self, name: &str, refusal: LocalSocketRefusal) -> Value {
        eprintln!("{}", SortedJson::text(&self.failed_event(name, refusal)));
        json!({ "refused": refusal.word() })
    }

    fn failed_event(&self, name: &str, refusal: LocalSocketRefusal) -> Value {
        json!({
            "event": Self::FAILED_EVENT,
            "request_id": self.request_id,
            "name": name.chars().take(Self::LOGGED_NAME).collect::<String>(),
            "reason": refusal.word(),
        })
    }

    fn text<'command>(command: &'command Value, member: &str) -> Option<&'command str> {
        command.get(member).and_then(Value::as_str)
    }

    fn is_one_line(line: &str) -> bool {
        !line.contains(Self::LINE_BREAKS)
    }
}

#[cfg(all(test, unix))]
#[path = "local_socket_calls_tests.rs"]
mod tests;
