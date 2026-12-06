use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::fake_launcher::FakeLauncher;
use crate::process_tree::ProcessTree;
use std::error::Error;
use std::fs::File;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

struct NeverRule;

impl NeverRule {
    const KEY: &'static str = "keyfile_value_not_a_real_secret_00000000000";
    const READY: &'static str = "ready at ";
    const LINKED: &'static str = "yckr: frontend linked";
    const GONE: &'static str = "yckr: frontend gone";

    fn dumps(root: u32) -> Result<Vec<String>, Box<dyn Error>> {
        ProcessTree::with_descendants(root)?
            .into_iter()
            .map(ProcessTree::arguments_and_environment)
            .collect()
    }

    fn holds_none(texts: &[String], hidden: &[&str]) -> bool {
        texts
            .iter()
            .all(|text| hidden.iter().all(|value| !text.contains(value)))
    }

    fn printed(lines: &[String], text: &str) -> bool {
        lines.iter().any(|line| line.contains(text))
    }

    fn stdout_file(folder: &Path) -> Result<(File, std::path::PathBuf), Box<dyn Error>> {
        let path = folder.join("stdout.txt");
        Ok((File::create(&path)?, path))
    }

    fn set_owner_only(path: &Path) -> TestResult {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
}

#[test]
fn the_secret_and_the_token_are_never_in_argv_environment_or_output() -> TestResult {
    let project = BackendProject::new()?;
    let (mut controlled, address) = ControlledBackend::linked(&project)?;
    let secret = ControlledBackend::secret(&project)?;
    let hidden = [secret.as_str(), FakeLauncher::TOKEN];
    let (items, _items_body) = ControlledBackend::get(&address, "/items", Some(&secret))?;
    let (status, _status_body) = ControlledBackend::get_status(&address, Some(&secret))?;
    let linked = controlled.connection.receive_event()?;
    let dumps = NeverRule::dumps(controlled.backend.pid())?;
    let gone = controlled.connection.receive_event()?;
    controlled.backend.wait_for(
        NeverRule::GONE,
        Duration::from_secs(ControlledBackend::GONE_SECONDS),
    )?;
    controlled.connection.shutdown(2_000)?;
    let _stopping = controlled.connection.receive_event()?;
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop after shutdown")?;
    let lines = controlled.backend.all_lines();
    let printed = controlled.connection.all_lines();
    let protocol = printed.get(1..).unwrap_or_default().join("\n");
    assert_eq!(items, 200);
    assert_eq!(status, 200);
    assert_eq!(linked.detail.as_deref(), Some("frontend linked"));
    assert_eq!(gone.detail.as_deref(), Some("frontend gone"));
    assert!(dumps.len() > 1, "kyckr started no child: {dumps:?}");
    assert!(
        dumps[0].contains(BackendProject::PROBE_VALUE),
        "{}",
        dumps[0]
    );
    assert!(NeverRule::holds_none(&dumps, &hidden), "{dumps:?}");
    assert!(NeverRule::printed(&lines, NeverRule::READY), "{lines:?}");
    assert!(NeverRule::printed(&lines, NeverRule::LINKED), "{lines:?}");
    assert!(NeverRule::printed(&lines, NeverRule::GONE), "{lines:?}");
    assert!(NeverRule::holds_none(&lines, &hidden), "{lines:?}");
    assert!(NeverRule::holds_none(&[protocol], &hidden));
    assert!(
        NeverRule::holds_none(&printed, &[secret.as_str()]),
        "{printed:?}"
    );
    assert_eq!(exited.code(), Some(0));
    Ok(())
}

#[test]
fn the_key_file_secret_is_never_in_argv_environment_or_output() -> TestResult {
    let project = BackendProject::new()?;
    let key = project.key_file(NeverRule::KEY)?;
    NeverRule::set_owner_only(&key)?;
    let key_text = key.to_string_lossy().into_owned();
    let folder = tempfile::tempdir()?;
    let (stdout, stdout_path) = NeverRule::stdout_file(folder.path())?;
    let mut command = project.command(&["--key-file", key_text.as_str()]);
    command.stdout(Stdio::from(stdout));
    let (mut backend, address) = RunningBackend::ready(command)?;
    let (items, _body) = ControlledBackend::get(&address, "/items", Some(NeverRule::KEY))?;
    let dumps = NeverRule::dumps(backend.pid())?;
    let lines = backend.all_lines();
    let status = backend.stop()?;
    let printed = std::fs::read_to_string(&stdout_path)?;
    assert_eq!(items, 200);
    assert!(dumps.len() > 1, "kyckr started no child: {dumps:?}");
    assert!(
        dumps[0].contains(BackendProject::PROBE_VALUE),
        "{}",
        dumps[0]
    );
    assert!(
        NeverRule::holds_none(&dumps, &[NeverRule::KEY]),
        "{dumps:?}"
    );
    assert!(NeverRule::printed(&lines, NeverRule::READY), "{lines:?}");
    assert!(
        NeverRule::holds_none(&lines, &[NeverRule::KEY]),
        "{lines:?}"
    );
    assert!(NeverRule::holds_none(&[printed], &[NeverRule::KEY]));
    assert!(status.success(), "{status}");
    Ok(())
}
