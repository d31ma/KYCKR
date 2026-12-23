use super::{PlannedCommand, RuntimeIdentity};

pub(super) struct ServerProcess;

impl ServerProcess {
    const NAME: &'static str = "KYCKR_SERVER_PROCESS";

    pub(super) fn mark(planned: &mut PlannedCommand) {
        if planned.runtime == RuntimeIdentity::Java {
            planned
                .command
                .env(Self::NAME, std::process::id().to_string());
        }
    }
}
