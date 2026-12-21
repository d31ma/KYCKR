use crate::Failure;
use crate::handler::{EgressEnforcement, HandlerSupervisorOptions};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperatorFloors {
    pub isolation: String,
    pub egress: String,
    pub runtime_hosts: Vec<String>,
}

impl Default for OperatorFloors {
    fn default() -> Self {
        Self {
            isolation: String::from(Self::ISOLATION),
            egress: String::from(Self::EGRESS),
            runtime_hosts: Vec::new(),
        }
    }
}

impl OperatorFloors {
    pub const ISOLATION: &'static str = "warm";
    pub const EGRESS: &'static str = "os";

    pub(crate) fn check(&self, options: &HandlerSupervisorOptions) -> Result<(), Failure> {
        options.isolation.check_floor(&self.isolation)?;
        let egress = EgressEnforcement::floor_named(&self.egress)?;
        options.check_egress_floor(egress)
    }
}
