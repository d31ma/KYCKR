use super::outgoing_hosts_answer::OutgoingHostsAnswer;
use crate::Failure;
use crate::handler::{HandlerSupervisor, RuntimeHosts};
use crate::project::ScheduledWorker;
use std::sync::Arc;
use yckr_contracts::HandlerResponse;

pub(in crate::server) struct WorkerHosts {
    caller: String,
}

impl WorkerHosts {
    const NO_CHANGE: [&'static str; 2] = ["", "null"];
    const SUCCESS: std::ops::Range<u16> = 200..300;

    pub(in crate::server) fn of(worker: &ScheduledWorker) -> Option<Self> {
        worker.changes_outgoing_hosts().map(|_| Self {
            caller: format!("worker {}", worker.relative()),
        })
    }

    pub(in crate::server) fn supervisor(
        worker: &ScheduledWorker,
        supervisor: &Arc<HandlerSupervisor>,
    ) -> Arc<HandlerSupervisor> {
        worker.changes_outgoing_hosts().map_or_else(
            || Arc::clone(supervisor),
            |group| Arc::new(supervisor.trying_outgoing_hosts(group)),
        )
    }

    pub(in crate::server) fn change(
        &self,
        runtime: Option<&RuntimeHosts>,
        answer: &HandlerResponse,
    ) -> Result<(), Failure> {
        runtime
            .zip(Self::new_list(answer))
            .map_or(Ok(()), |(hosts, list)| self.replace(hosts, list))
    }

    fn replace(&self, hosts: &RuntimeHosts, list: &str) -> Result<(), Failure> {
        let entries = OutgoingHostsAnswer::entries(list.as_bytes())?;
        hosts.replace(&self.caller, &entries)
    }

    fn new_list(answer: &HandlerResponse) -> Option<&str> {
        answer
            .body
            .as_ref()
            .map(|body| body.data.trim())
            .filter(|_| Self::SUCCESS.contains(&answer.status))
            .filter(|list| !Self::NO_CHANGE.contains(list))
    }
}
