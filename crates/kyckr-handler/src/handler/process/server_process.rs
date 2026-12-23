use super::RuntimeIdentity;

pub(super) struct ServerProcess;

impl ServerProcess {
    const NAME: &'static str = "KYCKR_SERVER_PROCESS";

    pub(super) fn of(runtime: RuntimeIdentity) -> Option<(&'static str, String)> {
        (runtime == RuntimeIdentity::Java).then(|| (Self::NAME, std::process::id().to_string()))
    }
}
