use super::backend_discovery::BackendDiscovery;
use super::{Toolchain, ToolchainState};
use crate::Failure;
use crate::handler::{
    HandlerSupervisorOptions, RuntimeProbe, RuntimeProbeResult, RuntimeProbeState,
    RuntimeRequirements,
};
use std::collections::BTreeSet;
use std::path::Path;

pub struct BackendToolchains {
    extensions: BTreeSet<String>,
}

impl BackendToolchains {
    pub fn discover(root: &Path) -> Result<Self, Failure> {
        let workers = crate::Workers::discover(root)?;
        let extensions = BackendDiscovery::extensions(root, &workers);
        Ok(Self { extensions })
    }

    pub fn probe(&self, options: &HandlerSupervisorOptions) -> Result<Vec<Toolchain>, Failure> {
        let requirements =
            RuntimeRequirements::from_extensions(self.extensions.iter().map(String::as_str));
        let resolved = requirements.resolve(&options.runtimes, &options.isolation)?;
        let probes = RuntimeProbe::all_sync(resolved, &options.environment)?;
        Ok(probes.iter().map(Self::runtime).collect())
    }

    fn runtime(result: &RuntimeProbeResult) -> Toolchain {
        let requirement = result.requirement();
        Toolchain {
            requirement: requirement.label().to_owned(),
            command: requirement.command_label().to_owned(),
            state: Self::runtime_state(result.state()),
            install: requirement.help().to_owned(),
            required: true,
        }
    }

    fn runtime_state(state: RuntimeProbeState) -> ToolchainState {
        match state {
            RuntimeProbeState::Ready => {
                ToolchainState::Ready(String::from("deployment readiness probe succeeded"))
            }
            RuntimeProbeState::Missing => ToolchainState::Missing,
            RuntimeProbeState::Incomplete => ToolchainState::Incomplete(String::from(
                "deployment readiness probe did not complete successfully",
            )),
            RuntimeProbeState::Stopped => ToolchainState::Incomplete(String::from(
                "deployment readiness probe was stopped by a stop signal",
            )),
        }
    }
}
