use super::RuntimeIdentity;

pub(super) struct ServerProcess;

impl ServerProcess {
    const NAME: &'static str = "KYCKR_SERVER_PROCESS";

    pub(super) fn of(runtime: RuntimeIdentity) -> Option<(&'static str, String)> {
        Self::watched(runtime).then(|| (Self::NAME, std::process::id().to_string()))
    }

    fn watched(runtime: RuntimeIdentity) -> bool {
        let same_machine = runtime != RuntimeIdentity::Firecracker;
        [runtime == RuntimeIdentity::Java, cfg!(unix) && same_machine].contains(&true)
    }
}
