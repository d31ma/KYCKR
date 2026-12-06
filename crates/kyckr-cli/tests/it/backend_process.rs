use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::process_tree::ProcessTree;
use std::error::Error;
use std::process::Command;

struct BackendProcess;

impl BackendProcess {
    const FRONTEND: &'static str = "kwyckr";

    fn executable(pid: u32) -> Result<String, Box<dyn Error>> {
        let output = Command::new("ps")
            .args(["-o", "comm=", "-p", &pid.to_string()])
            .output()?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }

    fn child_executables(root: u32) -> Result<Vec<String>, Box<dyn Error>> {
        ProcessTree::with_descendants(root)?
            .into_iter()
            .skip(1)
            .map(Self::executable)
            .collect()
    }
}

#[test]
fn kyckr_serve_runs_no_kwyckr_process_in_its_tree() -> TestResult {
    let project = BackendProject::new()?;
    let (backend, address) = RunningBackend::ready(project.command(&[]))?;
    let secret = ControlledBackend::secret(&project)?;
    let (code, body) = ControlledBackend::get(&address, "/items", Some(&secret))?;
    let children = BackendProcess::child_executables(backend.pid())?;
    let status = backend.stop()?;
    assert_eq!(code, 200, "{body}");
    assert!(
        children
            .iter()
            .all(|executable| !executable.contains(BackendProcess::FRONTEND)),
        "{children:?}"
    );
    assert!(status.success(), "{status}");
    Ok(())
}
