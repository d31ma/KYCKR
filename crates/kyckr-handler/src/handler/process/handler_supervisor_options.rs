use super::handler_deadline::HandlerDeadline;
use super::{EnvironmentPolicy, HandlerLogLevel, HandlerRuntimePrograms};
use crate::Failure;
use crate::KyckrCode;
use crate::handler::{EgressEnforcement, LocalSockets, YonIsolationPolicy};
use std::time::Duration;
use yckr_core::failure::diagnostic;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HandlerSupervisorOptions {
    pub application: crate::ApplicationConfig,
    pub default_timeout: Duration,
    pub cancellation_grace: Duration,
    pub stderr_limit: usize,
    pub max_concurrency: usize,
    pub runtimes: HandlerRuntimePrograms,
    pub environment: EnvironmentPolicy,
    pub isolation: YonIsolationPolicy,
    pub egress: EgressEnforcement,
    pub local_sockets: LocalSockets,
    pub log_level: HandlerLogLevel,
    pub shows_error_text: bool,
}

impl Default for HandlerSupervisorOptions {
    fn default() -> Self {
        Self {
            application: crate::ApplicationConfig::default(),
            default_timeout: HandlerDeadline::DEFAULT,
            cancellation_grace: Self::DEFAULT_CANCEL_GRACE,
            stderr_limit: Self::DEFAULT_STDERR_LIMIT,
            max_concurrency: Self::DEFAULT_MAX_CONCURRENCY,
            runtimes: HandlerRuntimePrograms::default(),
            environment: EnvironmentPolicy::default(),
            isolation: YonIsolationPolicy::default(),
            egress: EgressEnforcement::default(),
            local_sockets: LocalSockets::default(),
            log_level: HandlerLogLevel::default(),
            shows_error_text: false,
        }
    }
}

impl HandlerSupervisorOptions {
    const DEFAULT_CANCEL_GRACE: Duration = Duration::from_millis(100);
    const MAX_CANCEL_GRACE: Duration = Duration::from_secs(5);
    const DEFAULT_STDERR_LIMIT: usize = 64 * 1024;
    const DEFAULT_MAX_CONCURRENCY: usize = 16;

    pub fn from_application(application: crate::ApplicationConfig) -> Result<Self, Failure> {
        let document = YonIsolationPolicy::document_of(&application)?;
        let isolation = YonIsolationPolicy::from_document(&document)?;
        Ok(Self {
            local_sockets: LocalSockets::from_document(&document)?.allowed_in(&isolation)?,
            isolation,
            egress: EgressEnforcement::from_document(&document)?,
            default_timeout: HandlerDeadline::from_document(&document)?,
            log_level: HandlerLogLevel::from_document(&document),
            runtimes: HandlerRuntimePrograms::from_document(&document),
            application,
            ..Self::default()
        })
    }

    pub fn check_egress_floor(&self, floor: EgressEnforcement) -> Result<(), Failure> {
        self.egress.check_floor(floor)
    }

    pub(super) fn check_limits(&self) -> Result<(), Failure> {
        self.check_positive_limits()?;
        self.check_timeout()?;
        self.check_cancellation_grace()
    }

    fn check_positive_limits(&self) -> Result<(), Failure> {
        if self.max_concurrency == 0 || self.stderr_limit == 0 {
            return Err(Self::invalid_limits());
        }
        Ok(())
    }

    fn check_timeout(&self) -> Result<(), Failure> {
        if self.default_timeout.is_zero() || self.default_timeout > HandlerDeadline::LARGEST {
            return Err(Self::invalid_limits());
        }
        Ok(())
    }

    fn check_cancellation_grace(&self) -> Result<(), Failure> {
        if self.cancellation_grace > Self::MAX_CANCEL_GRACE {
            return Err(Self::invalid_limits());
        }
        Ok(())
    }

    fn invalid_limits() -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2007),
            "Handler supervisor resource limits are invalid.",
            Some(String::from(
                "Use 1..=300 seconds, positive concurrency/stderr limits, and at most 5 seconds cancellation grace.",
            )),
            None,
        ))
    }
}
