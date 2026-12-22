use super::{EgressConfinement, EgressEnforcement, EgressProxy, RuntimeHosts};
use crate::Failure;
use crate::handler::resources::ResourceDoor;
use std::sync::Arc;
use tokio::process::Command;
use yckr_core::safety::DeclaredHosts;

#[derive(Clone, Debug)]
pub(crate) struct EgressSetup {
    proxy: String,
    door: Arc<ResourceDoor>,
    confinement: EgressConfinement,
}

impl EgressSetup {
    const SCHEME: &'static str = "http://";

    pub(crate) async fn start(
        hosts: DeclaredHosts,
        required: bool,
        enforcement: EgressEnforcement,
    ) -> Result<Self, Failure> {
        Self::start_with_runtime(hosts, Arc::new(RuntimeHosts::off()), required, enforcement).await
    }

    pub(crate) async fn start_with_runtime(
        hosts: DeclaredHosts,
        runtime: Arc<RuntimeHosts>,
        required: bool,
        enforcement: EgressEnforcement,
    ) -> Result<Self, Failure> {
        let guard = EgressProxy::start_guarded(hosts, runtime).await?;
        let door = ResourceDoor::open().await?;
        let confinement =
            EgressConfinement::prepare(enforcement, required, &[guard.port(), door.port()]).await?;
        Ok(Self {
            proxy: format!("{}{guard}", Self::SCHEME),
            door,
            confinement,
        })
    }

    pub(crate) fn apply_environment(&self, command: &mut Command) {
        EgressProxy::apply(&self.proxy, command);
    }

    pub(crate) fn guard_address(&self) -> &str {
        self.proxy.trim_start_matches(Self::SCHEME)
    }

    pub(crate) fn confine(&self, command: &mut Command) {
        self.confinement.apply(command);
    }

    pub(in crate::handler) const fn door(&self) -> &Arc<ResourceDoor> {
        &self.door
    }
}
