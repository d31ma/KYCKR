use super::ServerResponse;
use crate::handler::{RuntimeHostEntry, RuntimeHosts};
use crate::{Failure, KyckrCode};
use axum::body::{Body, Bytes};
use axum::http::response::Parts;
use axum::http::{Response, StatusCode};
use serde_json::Value;
use yckr_core::failure::diagnostic;
use yckr_core::plan::Route;

pub(in crate::server) struct OutgoingHostsAnswer;

impl OutgoingHostsAnswer {
    const CODE: u16 = 2221;
    const ANSWER_BYTES: usize = 1024 * 1024;
    const HOST: &'static str = "host";
    const PORT: &'static str = "port";
    const LOCAL: &'static str = "local";
    const CALLER_FIELDS: [&'static str; 3] = ["user", "id", "name"];
    const UNNAMED_CALLER: &'static str = "a caller without a name";
    const NOT_A_LIST: &'static str = "The new outgoing host list was refused: the handler answer is not a list of models with host and port.";
    const HINT: &'static str = "Return the full new list of the group, for example [{\"host\": \"files.example.com\", \"port\": 443}]. Nothing was changed.";

    pub(in crate::server) async fn apply(
        runtime: Option<&RuntimeHosts>,
        mapping: &Route,
        identity: Option<&Value>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let target = Self::target(runtime, mapping, &answer);
        Self::change_or_pass(target, identity, answer).await
    }

    pub(in crate::server) fn caller(identity: Option<&Value>) -> String {
        let named = identity.and_then(Self::name);
        named.unwrap_or(Self::UNNAMED_CALLER).to_owned()
    }

    fn target<'a>(
        runtime: Option<&'a RuntimeHosts>,
        mapping: &Route,
        answer: &Response<Body>,
    ) -> Option<&'a RuntimeHosts> {
        let marked = mapping.changes_outgoing_hosts.is_some();
        let succeeded = answer.status().is_success();
        runtime.filter(|_| [marked, succeeded] == [true, true])
    }

    async fn change_or_pass(
        target: Option<&RuntimeHosts>,
        identity: Option<&Value>,
        answer: Response<Body>,
    ) -> Response<Body> {
        match target {
            Some(hosts) => Self::change(hosts, identity, answer).await,
            None => answer,
        }
    }

    async fn change(
        hosts: &RuntimeHosts,
        identity: Option<&Value>,
        answer: Response<Body>,
    ) -> Response<Body> {
        let (parts, body) = answer.into_parts();
        let bytes = axum::body::to_bytes(body, Self::ANSWER_BYTES)
            .await
            .unwrap_or_default();
        let changed = Self::entries(&bytes)
            .and_then(|entries| hosts.replace(&Self::caller(identity), &entries));
        Self::finish(changed, parts, bytes)
    }

    fn finish(changed: Result<(), Failure>, parts: Parts, bytes: Bytes) -> Response<Body> {
        match changed {
            Ok(()) => Response::from_parts(parts, Body::from(bytes)),
            Err(failure) => {
                ServerResponse::text(StatusCode::UNPROCESSABLE_ENTITY, &failure.to_string())
            }
        }
    }

    pub(in crate::server) fn entries(bytes: &[u8]) -> Result<Vec<RuntimeHostEntry>, Failure> {
        let value = serde_json::from_slice::<Value>(bytes).map_err(|_| Self::not_a_list())?;
        let items = value.as_array().ok_or_else(Self::not_a_list)?;
        items.iter().map(Self::entry).collect()
    }

    fn entry(value: &Value) -> Result<RuntimeHostEntry, Failure> {
        let host = value.get(Self::HOST).and_then(Value::as_str);
        let port = value
            .get(Self::PORT)
            .and_then(Value::as_u64)
            .and_then(|port| u16::try_from(port).ok());
        let local = Self::local(value.get(Self::LOCAL)).ok_or_else(Self::not_a_list)?;
        host.zip(port)
            .map(|(host, port)| RuntimeHostEntry::with_mark(host, port, local))
            .ok_or_else(Self::not_a_list)
    }

    fn local(value: Option<&Value>) -> Option<bool> {
        value.map_or(Some(false), Value::as_bool)
    }

    fn name(identity: &Value) -> Option<&str> {
        Self::CALLER_FIELDS
            .iter()
            .find_map(|field| identity.get(field).and_then(Value::as_str))
    }

    fn not_a_list() -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            String::from(Self::NOT_A_LIST),
            Some(String::from(Self::HINT)),
            None,
        ))
    }
}
