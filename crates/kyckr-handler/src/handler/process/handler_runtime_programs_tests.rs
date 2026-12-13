#![allow(clippy::expect_used)]

use super::HandlerRuntimePrograms;
use std::ffi::OsString;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

pub struct InstalledPrograms;

impl InstalledPrograms {
    fn folder(names: &[&str]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().expect("program folder");
        for name in names {
            let file_name = if cfg!(windows) {
                format!("{name}.exe")
            } else {
                (*name).to_owned()
            };
            let path = folder.path().join(file_name);
            std::fs::write(&path, "").expect("program");
            Self::make_runnable(&path);
        }
        folder
    }

    #[cfg(unix)]
    fn make_runnable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("mode");
    }

    #[cfg(not(unix))]
    fn make_runnable(_path: &Path) {}

    #[must_use]
    pub fn runtimes(names: &[&str], configured: Option<&str>) -> HandlerRuntimePrograms {
        let folder = Self::folder(names);
        let paths = folder.path().as_os_str().to_os_string();
        HandlerRuntimePrograms::from_settings(
            |name| match name {
                HandlerRuntimePrograms::JAVASCRIPT_PROPERTY => configured.map(OsString::from),
                _ => None,
            },
            &paths,
        )
    }

    #[cfg(test)]
    fn javascript(names: &[&str], configured: Option<&str>) -> PathBuf {
        Self::runtimes(names, configured).javascript
    }
}

#[test]
fn bun_runs_javascript_when_node_is_missing() {
    assert_eq!(
        InstalledPrograms::javascript(&["bun"], None),
        Path::new("bun")
    );
    assert_eq!(
        InstalledPrograms::javascript(&["bun", "node"], None),
        Path::new("node")
    );
    assert_eq!(InstalledPrograms::javascript(&[], None), Path::new("node"));
    assert_eq!(
        InstalledPrograms::javascript(&["bun"], Some("deno")),
        Path::new("deno")
    );
}

#[test]
fn the_runtime_programs_come_from_the_application_file() {
    let document = serde_json::json!({"yon": {"runtimes": {
        "javascript": "deno", "python": "/opt/python3", "ruby": "ruby4"
    }}});
    let runtimes = HandlerRuntimePrograms::from_document(&document);
    assert_eq!(runtimes.javascript, Path::new("deno"));
    assert_eq!(runtimes.python, Path::new("/opt/python3"));
    assert_eq!(runtimes.ruby, Path::new("ruby4"));
}
