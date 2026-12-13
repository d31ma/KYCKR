use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use std::error::Error;
use std::path::Path;

fn mode_of(path: &Path) -> Result<u32, Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt as _;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
}

fn set_mode(path: &Path, mode: u32) -> TestResult {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[test]
fn kyckr_serve_writes_a_private_record_and_removes_it_when_stopped() -> TestResult {
    let project = BackendProject::new()?;
    let (backend, address) = RunningBackend::ready(project.command(&[]))?;
    let record_path = project.only_record()?;
    let folder = record_path.parent().ok_or("the record has no folder")?;
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(&record_path)?)?;
    assert_eq!(mode_of(&record_path)?, 0o600);
    assert_eq!(mode_of(folder)?, 0o700);
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    assert_eq!(record["product"], "kyckr");
    assert_eq!(record["address"], address.as_str());
    assert_eq!(record["pid"], backend.pid());
    let status = backend.stop()?;
    assert!(status.success(), "{status}");
    assert!(!record_path.exists(), "the record was left behind");
    Ok(())
}

#[test]
fn a_second_kyckr_serve_for_the_same_project_is_refused() -> TestResult {
    let project = BackendProject::new()?;
    let (first, _address) = RunningBackend::ready(project.command(&[]))?;
    let (status, stderr) = RunningBackend::refused(project.command(&[]))?;
    let expected = format!(
        "a kyckr backend already runs for {} (pid {})",
        project.root()?.display(),
        first.pid()
    );
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&expected), "{stderr}");
    assert_eq!(project.records()?.len(), 1);
    let stopped = first.stop()?;
    assert!(stopped.success(), "{stopped}");
    Ok(())
}

#[test]
fn a_key_file_that_others_can_read_is_refused() -> TestResult {
    let project = BackendProject::new()?;
    let key = project.key_file(BackendProject::VALID_KEY)?;
    set_mode(&key, 0o644)?;
    let key_text = key.to_string_lossy().into_owned();
    let (status, stderr) =
        RunningBackend::refused(project.command(&["--key-file", key_text.as_str()]))?;
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("was refused"), "{stderr}");
    assert!(stderr.contains("only its owner may read it"), "{stderr}");
    assert!(project.records()?.is_empty());
    Ok(())
}

#[test]
fn a_key_file_without_one_secret_is_refused() -> TestResult {
    let project = BackendProject::new()?;
    let key = project.key_file("not a secret\n")?;
    set_mode(&key, 0o600)?;
    let key_text = key.to_string_lossy().into_owned();
    let (status, stderr) =
        RunningBackend::refused(project.command(&["--key-file", key_text.as_str()]))?;
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("must hold one secret"), "{stderr}");
    assert!(project.records()?.is_empty());
    Ok(())
}

#[test]
fn a_backend_with_a_key_file_writes_no_rendezvous_record() -> TestResult {
    let project = BackendProject::new()?;
    let key = project.key_file(BackendProject::VALID_KEY)?;
    set_mode(&key, 0o600)?;
    let key_text = key.to_string_lossy().into_owned();
    let (backend, address) =
        RunningBackend::ready(project.command(&["--key-file", key_text.as_str()]))?;
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    assert!(project.records()?.is_empty());
    let status = backend.stop()?;
    assert!(status.success(), "{status}");
    Ok(())
}

#[test]
fn kyckr_serve_refuses_a_profile_without_its_file() -> TestResult {
    let project = BackendProject::new()?;
    let (status, stderr) = RunningBackend::refused(project.command(&["--profile", "lambda"]))?;
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("selected profiles must exist"), "{stderr}");
    assert!(project.records()?.is_empty());
    Ok(())
}

#[test]
fn kyckr_serve_makes_a_missing_cache_base_folder() -> TestResult {
    let project = BackendProject::new()?;
    project.remove_cache_base()?;
    let (backend, _address) = RunningBackend::ready(project.command(&[]))?;
    assert!(project.only_record()?.is_file());
    assert_eq!(mode_of(&project.cache_base())?, 0o700);
    drop(backend);
    Ok(())
}

#[test]
fn kyckr_serve_names_a_cache_base_folder_it_cannot_make() -> TestResult {
    let project = BackendProject::new()?;
    project.remove_cache_base()?;
    std::fs::write(project.cache_base(), "not a folder")?;
    let output = project.command(&[]).output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(diagnostic.contains("KY1302"), "{diagnostic}");
    assert!(
        diagnostic.contains(&project.cache_base().display().to_string()),
        "{diagnostic}"
    );
    Ok(())
}
