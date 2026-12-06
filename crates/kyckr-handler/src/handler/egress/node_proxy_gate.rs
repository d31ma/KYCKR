use crate::Failure;
use crate::handler::readiness::RuntimeRequirement;
use crate::handler::{EnvironmentPolicy, HandlerRuntimePrograms, RuntimeProbe, RuntimeProbeResult};
use std::sync::Arc;
use tokio::sync::OnceCell;

#[derive(Clone, Debug, Default)]
pub(crate) struct NodeProxyGate {
    verdict: Arc<OnceCell<Result<(), Failure>>>,
}

impl NodeProxyGate {
    const STOPPED_CODE: u16 = 2116;

    pub(crate) async fn check(
        &self,
        runtimes: &HandlerRuntimePrograms,
        environment: &EnvironmentPolicy,
    ) -> Result<(), Failure> {
        let verdict = self
            .verdict
            .get_or_try_init(|| Self::kept_verdict(runtimes, environment))
            .await;
        verdict.and_then(Clone::clone)
    }

    async fn kept_verdict(
        runtimes: &HandlerRuntimePrograms,
        environment: &EnvironmentPolicy,
    ) -> Result<Result<(), Failure>, Failure> {
        let verdict = Self::probe(runtimes, environment).await;
        Self::unless_stopped(verdict)
    }

    fn unless_stopped(verdict: Result<(), Failure>) -> Result<Result<(), Failure>, Failure> {
        match verdict {
            Err(failure) if Self::is_stopped(&failure) => Err(failure),
            kept => Ok(kept),
        }
    }

    fn is_stopped(failure: &Failure) -> bool {
        failure
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.number())
            .eq([Self::STOPPED_CODE])
    }

    async fn probe(
        runtimes: &HandlerRuntimePrograms,
        environment: &EnvironmentPolicy,
    ) -> Result<(), Failure> {
        let requirement = RuntimeRequirement::node_proxy_switch(runtimes);
        let results = RuntimeProbe::all(vec![requirement], environment).await?;
        RuntimeProbeResult::failure(&results).map_or(Ok(()), Err)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::NodeProxyGate;
    use crate::handler::{EnvironmentPolicy, HandlerRuntimePrograms};
    use std::error::Error;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    fn fake_node(folder: &Path, ending: &str) -> Result<HandlerRuntimePrograms, Box<dyn Error>> {
        let program = folder.join("node");
        let counter = folder.join("runs");
        let script = format!("#!/bin/sh\necho run >> '{}'\n{ending}\n", counter.display());
        std::fs::write(&program, script)?;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))?;
        Ok(HandlerRuntimePrograms {
            javascript: program,
            ..HandlerRuntimePrograms::default()
        })
    }

    fn runs(folder: &Path) -> Result<usize, Box<dyn Error>> {
        Ok(std::fs::read_to_string(folder.join("runs"))?
            .lines()
            .count())
    }

    async fn checked_twice(ending: &str) -> Result<(Vec<String>, usize), Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let runtimes = fake_node(folder.path(), ending)?;
        let environment = EnvironmentPolicy::default();
        let gate = NodeProxyGate::default();
        let first = gate.check(&runtimes, &environment).await;
        let second = gate.check(&runtimes, &environment).await;
        let failures = [first, second]
            .into_iter()
            .map(|verdict| {
                verdict
                    .err()
                    .map(|failure| failure.to_string())
                    .unwrap_or_default()
            })
            .collect();
        Ok((failures, runs(folder.path())?))
    }

    #[tokio::test]
    async fn a_stopped_probe_is_reported_and_probed_again() -> Result<(), Box<dyn Error>> {
        let (failures, runs) = checked_twice("kill -INT $$").await?;
        assert!(
            failures.iter().all(|failure| failure.contains("KY2116")),
            "{failures:?}"
        );
        assert_eq!(runs, 2, "a stopped verdict must not be kept");
        Ok(())
    }

    #[tokio::test]
    async fn a_real_failure_is_kept() -> Result<(), Box<dyn Error>> {
        let (failures, runs) = checked_twice("exit 1").await?;
        assert!(
            failures.iter().all(|failure| failure.contains("KY2101")),
            "{failures:?}"
        );
        assert_eq!(runs, 1, "a real failure is kept as before");
        Ok(())
    }
}
