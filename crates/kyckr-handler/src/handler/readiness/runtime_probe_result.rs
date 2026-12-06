use super::{RuntimeProbeState, RuntimeRequirement};
use crate::Failure;
use crate::KyckrCode;
use yckr_core::failure::diagnostic;
use yckr_diagnostics::Diagnostic;

#[derive(Clone)]
pub struct RuntimeProbeResult {
    requirement: RuntimeRequirement,
    state: RuntimeProbeState,
}

impl RuntimeProbeResult {
    pub(super) fn new(requirement: RuntimeRequirement, state: RuntimeProbeState) -> Self {
        Self { requirement, state }
    }

    #[must_use]
    pub fn requirement(&self) -> &RuntimeRequirement {
        &self.requirement
    }

    #[must_use]
    pub const fn state(&self) -> RuntimeProbeState {
        self.state
    }

    pub(crate) fn failure(results: &[Self]) -> Option<Failure> {
        let diagnostics: Vec<Diagnostic> = results.iter().filter_map(Self::diagnostic).collect();
        Self::failure_from(diagnostics)
    }

    fn diagnostic(&self) -> Option<Diagnostic> {
        let label = self.requirement.label();
        let help = self.requirement.help();
        match self.state {
            RuntimeProbeState::Ready => None,
            RuntimeProbeState::Missing => Some(diagnostic(
                KyckrCode::from_number(2112),
                format!("Required {label} was not found."),
                Some(help.to_owned()),
                None,
            )),
            RuntimeProbeState::Incomplete => Some(diagnostic(
                KyckrCode::from_number(2101),
                format!("Required {label} is not usable."),
                Some(help.to_owned()),
                None,
            )),
            RuntimeProbeState::Stopped => Some(diagnostic(
                KyckrCode::from_number(2116),
                "Start-up was stopped by a stop signal.",
                None,
                None,
            )),
        }
    }

    fn failure_from(diagnostics: Vec<Diagnostic>) -> Option<Failure> {
        if diagnostics.is_empty() {
            return None;
        }
        Some(Failure::new(diagnostics))
    }
}
