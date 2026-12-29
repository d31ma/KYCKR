use crate::backend_support::{RunningBackend, TestResult};
use crate::process_tree::ProcessTree;
use std::error::Error;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(crate) struct FakePrograms {
    folder: tempfile::TempDir,
}

impl FakePrograms {
    pub(crate) const NODE: &'static str = "node";
    pub(crate) const GO: &'static str = "go";
    pub(crate) const DOTNET: &'static str = "dotnet";
    pub(crate) const FAILING_DOTNET_BUILD: &'static str = "#!/bin/sh\ncase \"$1\" in --list-runtimes) echo 'Microsoft.NETCore.App 10.0.0 [/fake]'; exit 0;; --version) echo '10.0.100'; exit 0;; esac\nexit 1\n";
    pub(crate) const HANGING_NODE: &'static str = "#!/bin/sh\nexec sleep 60\n";
    pub(crate) const HANGING_PROBE: &'static str = "sleep 60";
    pub(crate) const FAILING: &'static str = "#!/bin/sh\nexit 1\n";
    pub(crate) const SLOW_GO: &'static str = "#!/bin/sh\ncase \"$1\" in version) echo 'go version go1.99.0 darwin/arm64'; exit 0;; esac\nexec sleep 30\n";
    pub(crate) const STOPPING_CHECK: &'static str = "#!/bin/sh\ncase \"$1\" in version) echo $$ > \"$0.pid\"; kill -INT $PPID;; esac\nexec sleep 30\n";
    pub(crate) const SLOW_COMMAND: &'static str = "sleep 30";
    pub(crate) const GONE_WAIT: Duration = Duration::from_secs(1);
    const RECHECK_AFTER: Duration = Duration::from_secs(5);
    const POLL: Duration = Duration::from_millis(50);
    const LATE: &'static str = "#!/bin/sh\nsleep 2\nexec 'REAL' \"$@\"\n";
    const REAL: &'static str = "REAL";
    const SCRIPT_MODE: u32 = 0o755;
    const SHELL_LINE: &'static str = "#!/bin/sh\n";
    const FIRST_START_LINES: &'static str =
        "#!/bin/sh\ncase \"$1\" in first-start) exit 0;; esac\n";
    const FIRST_START: &'static str = "first-start";
    const PATH: &'static str = "PATH";
    const PID_EXTENSION: &'static str = "pid";

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            folder: tempfile::tempdir()?,
        })
    }

    pub(crate) fn write(&self, name: &str, body: &str) -> TestResult {
        let path = self.folder.path().join(name);
        let script = body.replacen(Self::SHELL_LINE, Self::FIRST_START_LINES, 1);
        std::fs::write(&path, script)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(Self::SCRIPT_MODE))?;
        Self::finish_first_start(&path)
    }

    pub(crate) fn write_late(&self, name: &str, real: &Path) -> TestResult {
        let body = Self::LATE.replace(Self::REAL, &real.display().to_string());
        self.write(name, &body)
    }

    pub(crate) fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub(crate) fn put_first_on_path(&self, command: &mut Command) -> TestResult {
        let inherited = std::env::var_os(Self::PATH).unwrap_or_default();
        let mut folders = vec![self.folder.path().to_path_buf()];
        folders.extend(std::env::split_paths(&inherited));
        command.env(Self::PATH, std::env::join_paths(folders)?);
        Ok(())
    }

    pub(crate) fn real(name: &str) -> Option<PathBuf> {
        let inherited = std::env::var_os(Self::PATH).unwrap_or_default();
        std::env::split_paths(&inherited)
            .map(|folder| folder.join(name))
            .find(|path| path.is_file())
    }

    pub(crate) fn child_running(
        backend: &mut RunningBackend,
        text: &str,
    ) -> Result<u32, Box<dyn Error>> {
        let parent = backend.pid();
        let mut found = Self::children_running(parent, text)?;
        while found.is_empty() && backend.is_running()? {
            std::thread::sleep(Self::POLL);
            found = Self::children_running(parent, text)?;
        }
        found
            .first()
            .copied()
            .ok_or_else(|| Self::ended_before(backend, text))
    }

    pub(crate) fn noted_pid(
        &self,
        backend: &mut RunningBackend,
        name: &str,
    ) -> Result<u32, Box<dyn Error>> {
        let path = self.folder.path().join(name);
        let note = path.with_extension(Self::PID_EXTENSION);
        while Self::read_pid(&note).is_none() && backend.is_running()? {
            std::thread::sleep(Self::POLL);
        }
        Self::read_pid(&note).ok_or_else(|| Self::ended_before(backend, name))
    }

    pub(crate) fn running_with(text: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let listing = Self::listing()?;
        Ok(listing
            .lines()
            .filter(|line| line.contains(text))
            .map(str::to_owned)
            .collect())
    }

    pub(crate) fn left_now_and_later(pids: &[u32]) -> Result<(Vec<u32>, Vec<u32>), Box<dyn Error>> {
        let now = ProcessTree::left_running(pids, Self::GONE_WAIT)?;
        std::thread::sleep(Self::RECHECK_AFTER);
        let later = ProcessTree::running(pids)?;
        Ok((now, later))
    }

    fn finish_first_start(program: &Path) -> TestResult {
        let status = Command::new(program).arg(Self::FIRST_START).status()?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| format!("{} did not start: {status}", program.display()).into())
    }

    fn ended_before(backend: &mut RunningBackend, program: &str) -> Box<dyn Error> {
        let lines = backend.all_lines();
        format!("kyckr ended before {program:?} was seen: {lines:?}").into()
    }

    fn read_pid(note: &Path) -> Option<u32> {
        let text = std::fs::read_to_string(note).ok()?;
        text.trim().parse().ok()
    }

    fn children_running(parent: u32, text: &str) -> Result<Vec<u32>, Box<dyn Error>> {
        let listing = Self::listing()?;
        Ok(listing
            .lines()
            .filter(|line| line.contains(text))
            .filter_map(|line| Self::child_of(line, parent))
            .collect())
    }

    fn child_of(line: &str, parent: u32) -> Option<u32> {
        let mut fields = line.split_whitespace();
        let pid: u32 = fields.next()?.parse().ok()?;
        let owner: u32 = fields.next()?.parse().ok()?;
        (owner == parent).then_some(pid)
    }

    fn listing() -> Result<String, Box<dyn Error>> {
        let output = Command::new("ps")
            .args(["-A", "-ww", "-o", "pid=,ppid=,command="])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}
