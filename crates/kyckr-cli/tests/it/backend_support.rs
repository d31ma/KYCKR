use std::error::Error;
use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub(crate) type TestResult = Result<(), Box<dyn Error>>;

pub(crate) struct BackendProject {
    workspace: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl BackendProject {
    pub(crate) const CONTROLLER_PATH: &'static str = "server/controllers/ItemsController.js";
    pub(crate) const CONTROLLER: &'static str = "@RequestRoute('/items')\n@Public\nexport class ItemsController {\n  /** @returns {string[]} */\n  @GetRoute\n  getItems() {\n    return ['ok']\n  }\n}\n";
    pub(crate) const RECORD_FILE: &'static str = "backend.json";
    const USER_CONFIG_FILE: &'static str = ".yckr/config.json";
    pub(crate) const KEY_FILE: &'static str = "backend.key";
    pub(crate) const VALID_KEY: &'static str = "fixture_token_not_a_secret_0000000000000000";
    pub(crate) const PROBE: &'static str = "KYCKR_NEVER_RULE_PROBE";
    pub(crate) const PROBE_VALUE: &'static str = "the_environment_is_visible";
    #[cfg(target_os = "macos")]
    const CACHE_BASE: &'static str = "Library/Caches";
    #[cfg(not(target_os = "macos"))]
    const CACHE_BASE: &'static str = ".cache";
    const CACHE_BASE_MODE: u32 = 0o700;

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        let project = Self {
            workspace: tempfile::tempdir()?,
            home: Self::home()?,
        };
        project.write(Self::CONTROLLER_PATH, Self::CONTROLLER)?;
        Ok(project)
    }

    fn home() -> Result<tempfile::TempDir, Box<dyn Error>> {
        use std::os::unix::fs::DirBuilderExt as _;
        let home = tempfile::tempdir()?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(Self::CACHE_BASE_MODE)
            .create(home.path().join(Self::CACHE_BASE))?;
        Ok(home)
    }

    pub(crate) fn cache_base(&self) -> PathBuf {
        self.home.path().join(Self::CACHE_BASE)
    }

    pub(crate) fn remove_cache_base(&self) -> TestResult {
        std::fs::remove_dir(self.cache_base())?;
        Ok(())
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) -> TestResult {
        let path = self.workspace.path().join(relative);
        let folder = path.parent().ok_or("the file has no folder")?;
        std::fs::create_dir_all(folder)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    pub(crate) fn root(&self) -> Result<PathBuf, Box<dyn Error>> {
        Ok(self.workspace.path().canonicalize()?)
    }

    pub(crate) fn key_file(&self, contents: &str) -> Result<PathBuf, Box<dyn Error>> {
        let path = self.home.path().join(Self::KEY_FILE);
        std::fs::write(&path, contents)?;
        Ok(path)
    }

    pub(crate) fn write_user_config(&self, contents: &str) -> TestResult {
        let path = self.home.path().join(Self::USER_CONFIG_FILE);
        std::fs::create_dir_all(path.parent().ok_or("the file has no folder")?)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    pub(crate) fn command(&self, arguments: &[&str]) -> Command {
        let mut command = self.tool_command(&["serve"]);
        command.arg(self.workspace.path()).args(arguments);
        command
    }

    pub(crate) fn tool_command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .args(arguments)
            .env("HOME", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env_remove("XDG_RUNTIME_DIR")
            .env(Self::PROBE, Self::PROBE_VALUE)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command
    }

    pub(crate) fn records(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let mut found = Vec::new();
        let mut pending = vec![self.home.path().to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(&folder)? {
                let path = entry?.path();
                Self::sort(path, &mut pending, &mut found);
            }
        }
        Ok(found)
    }

    pub(crate) fn sort(path: PathBuf, pending: &mut Vec<PathBuf>, found: &mut Vec<PathBuf>) {
        if path.is_dir() {
            pending.push(path);
            return;
        }
        if path
            .file_name()
            .is_some_and(|name| name == Self::RECORD_FILE)
        {
            found.push(path);
        }
    }

    pub(crate) fn only_record(&self) -> Result<PathBuf, Box<dyn Error>> {
        let records = self.records()?;
        assert_eq!(records.len(), 1, "{records:?}");
        Ok(records[0].clone())
    }
}

pub(crate) struct RunningBackend {
    child: Child,
    lines: Receiver<String>,
    reader: JoinHandle<()>,
    seen: Vec<String>,
}

impl RunningBackend {
    pub(crate) const READY_SECONDS: u64 = 120;
    pub(crate) const STOP_SECONDS: u64 = 120;
    pub(crate) const REFUSAL_SECONDS: u64 = 60;
    pub(crate) const READY: &'static str = "ready at ";
    const READER_SECONDS: u64 = 2;
    const POLL_MILLIS: u64 = 50;

    pub(crate) fn start(mut command: Command) -> Result<Self, Box<dyn Error>> {
        let mut child = command.spawn()?;
        let stderr = child.stderr.take().ok_or("kyckr has no stderr")?;
        let (sender, lines) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _sent = sender.send(line);
            }
        });
        Ok(Self {
            child,
            lines,
            reader,
            seen: Vec::new(),
        })
    }

    pub(crate) fn ready(command: Command) -> Result<(Self, String), Box<dyn Error>> {
        let mut backend = Self::start(command)?;
        let line = backend.wait_for(Self::READY, Duration::from_secs(Self::READY_SECONDS))?;
        let address = line
            .split(Self::READY)
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .ok_or("the ready line has no address")?
            .to_owned();
        Ok((backend, address))
    }

    pub(crate) fn wait_for(
        &mut self,
        text: &str,
        limit: Duration,
    ) -> Result<String, Box<dyn Error>> {
        let started = Instant::now();
        while started.elapsed() < limit {
            let line = self
                .lines
                .recv_timeout(limit.saturating_sub(started.elapsed()))?;
            self.seen.push(line.clone());
            if line.contains(text) {
                return Ok(line);
            }
        }
        Err(format!("kyckr did not print {text:?}: {:?}", self.seen).into())
    }

    pub(crate) fn stdin(&mut self) -> Result<std::process::ChildStdin, Box<dyn Error>> {
        Ok(self.child.stdin.take().ok_or("kyckr has no stdin")?)
    }

    pub(crate) fn stdout(&mut self) -> Result<std::process::ChildStdout, Box<dyn Error>> {
        Ok(self
            .child
            .stdout
            .take()
            .ok_or("kyckr has no piped stdout")?)
    }

    pub(crate) fn exited(&mut self) -> Result<Option<ExitStatus>, Box<dyn Error>> {
        Self::exited_within(&mut self.child, Duration::from_secs(Self::STOP_SECONDS))
    }

    pub(crate) fn is_running(&mut self) -> Result<bool, Box<dyn Error>> {
        Ok(self.child.try_wait()?.is_none())
    }

    pub(crate) fn wait_until_exit(&mut self) -> Result<ExitStatus, Box<dyn Error>> {
        Ok(self.child.wait()?)
    }

    pub(crate) fn exit_within(
        &mut self,
        limit: Duration,
    ) -> Result<Option<ExitStatus>, Box<dyn Error>> {
        Self::exited_within(&mut self.child, limit)
    }

    pub(crate) fn all_lines(&mut self) -> Vec<String> {
        let limit = self.reader_limit();
        Self::wait_for_reader(&self.reader, limit);
        let mut lines = self.seen.clone();
        lines.extend(self.lines.try_iter());
        lines
    }

    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    pub(crate) fn stop(mut self) -> Result<ExitStatus, Box<dyn Error>> {
        Self::terminate(self.child.id());
        Self::exited_within(&mut self.child, Duration::from_secs(Self::STOP_SECONDS))?
            .ok_or_else(|| "kyckr serve did not exit after SIGTERM".into())
    }

    pub(crate) fn refused(command: Command) -> Result<(ExitStatus, String), Box<dyn Error>> {
        let mut backend = Self::start(command)?;
        let exited = Self::exited_within(
            &mut backend.child,
            Duration::from_secs(Self::REFUSAL_SECONDS),
        )?;
        let status = exited.ok_or("kyckr serve did not refuse in time")?;
        Self::wait_for_reader(&backend.reader, Duration::from_secs(Self::READER_SECONDS));
        let stderr: Vec<String> = backend.lines.try_iter().collect();
        Ok((status, stderr.join("\n")))
    }

    pub(crate) fn exited_within(
        child: &mut Child,
        limit: Duration,
    ) -> Result<Option<ExitStatus>, Box<dyn Error>> {
        let started = Instant::now();
        while started.elapsed() < limit {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            std::thread::sleep(Duration::from_millis(Self::POLL_MILLIS));
        }
        Ok(None)
    }

    fn reader_limit(&mut self) -> Duration {
        match self.child.try_wait() {
            Ok(Some(_)) => Duration::from_secs(Self::READER_SECONDS),
            _ => Duration::ZERO,
        }
    }

    fn wait_for_reader(reader: &JoinHandle<()>, limit: Duration) {
        let started = Instant::now();
        while !reader.is_finished() && started.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(Self::POLL_MILLIS));
        }
    }

    pub(crate) fn terminate(pid: u32) {
        let _sent = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
    }

    pub(crate) fn send_signal(pid: u32, signal: &str) -> TestResult {
        let sent = Command::new("kill")
            .args([format!("-{signal}"), pid.to_string()])
            .status()?;
        if sent.success() {
            return Ok(());
        }
        Err(format!("kill -{signal} {pid} failed: {sent}").into())
    }
}

impl Drop for RunningBackend {
    fn drop(&mut self) {
        let running = matches!(self.child.try_wait(), Ok(None));
        if running {
            Self::terminate(self.child.id());
            let _exited =
                Self::exited_within(&mut self.child, Duration::from_secs(Self::STOP_SECONDS));
        }
    }
}
