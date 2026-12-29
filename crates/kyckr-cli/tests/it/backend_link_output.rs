#[cfg(unix)]
use crate::application_settings::ApplicationSettings;
use crate::fake_launcher::{FakeLauncher, LauncherConnection};
use std::error::Error;
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use yckr_contracts::{LauncherLine, LauncherMessage, ProductState};

type TestResult = Result<(), Box<dyn Error>>;

type Stopped = (ExitStatus, Vec<String>, Vec<String>);

struct LinkedBackend {
    workspace: tempfile::TempDir,
    home: tempfile::TempDir,
    child: Option<Child>,
    connection: Option<LauncherConnection>,
    stderr: Option<Receiver<String>>,
    seen: Vec<String>,
}

impl LinkedBackend {
    const JAVASCRIPT_PATH: &'static str = "server/controllers/ScriptItemsController.js";
    const JAVASCRIPT_CONTROLLER: &'static str = "@RequestRoute('/script-items')\n@Public\nexport class ScriptItemsController {\n  /** @returns {string[]} */\n  @GetRoute\n  getItems() {\n    YonLog.info('javascript handler log line')\n    return ['javascript']\n  }\n}\n";
    const PYTHON_PATH: &'static str = "server/controllers/PythonItemsController.py";
    const PYTHON_CONTROLLER: &'static str = "@request_route(\"/python-items\")\n@public\nclass PythonItemsController:\n    @get_route\n    def get_items(self) -> list[str]:\n        YonLog.info(\"python handler log line\")\n        return [\"python\"]\n";
    const JAVASCRIPT_ROUTE: &'static str = "/script-items";
    const PYTHON_ROUTE: &'static str = "/python-items";
    const JAVASCRIPT_ANSWER: &'static str = "javascript";
    const PYTHON_ANSWER: &'static str = "python";
    const JAVASCRIPT_LOG: &'static str = "javascript handler log line";
    const PYTHON_LOG: &'static str = "python handler log line";
    const RECORD_FILE: &'static str = "backend.json";
    const SECRET_HEADER: &'static str = "x-yckr-backend-secret";
    #[cfg(unix)]
    const MISSING_PROGRAM: &'static str = "missing-python";
    #[cfg(unix)]
    const MISSING_PROGRAM_CODE: &'static str = "KY2112";
    const MESSAGE_LIMIT: usize = 20;
    const GRACE_MS: u32 = 2_000;
    const EXIT_SECONDS: u64 = 20;
    const LOG_SECONDS: u64 = 30;
    const HTTP_SECONDS: u64 = 60;
    const DRAIN_SECONDS: u64 = 5;
    #[cfg(target_os = "macos")]
    const CACHE_BASE: &'static str = "Library/Caches";
    #[cfg(all(unix, not(target_os = "macos")))]
    const CACHE_BASE: &'static str = ".cache";
    #[cfg(unix)]
    const CACHE_BASE_MODE: u32 = 0o700;

    fn new(files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let backend = Self {
            workspace: tempfile::tempdir()?,
            home: tempfile::tempdir()?,
            child: None,
            connection: None,
            stderr: None,
            seen: Vec::new(),
        };
        backend.prepare_home()?;
        for (relative, contents) in files {
            backend.write(relative, contents)?;
        }
        Ok(backend)
    }

    #[cfg(unix)]
    fn prepare_home(&self) -> TestResult {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(Self::CACHE_BASE_MODE)
            .create(self.home.path().join(Self::CACHE_BASE))?;
        Ok(())
    }

    #[cfg(windows)]
    fn prepare_home(&self) -> TestResult {
        std::fs::create_dir_all(self.home.path())?;
        Ok(())
    }

    fn write(&self, relative: &str, contents: &str) -> TestResult {
        let path = self.workspace.path().join(relative);
        std::fs::create_dir_all(path.parent().ok_or("the file has no folder")?)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .arg("serve")
            .arg(self.workspace.path())
            .args(["--control", FakeLauncher::PIPES])
            .env("HOME", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env_remove("XDG_RUNTIME_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start(&mut self, command: Command) -> Result<String, Box<dyn Error>> {
        self.reach_ready(command)
            .map_err(|error| self.failed_start(error.as_ref()))
    }

    fn failed_start(&mut self, error: &dyn Error) -> Box<dyn Error> {
        let limit = Duration::from_secs(Self::EXIT_SECONDS);
        let ended = self
            .exit_within(limit)
            .map_or_else(|failure| failure.to_string(), |status| status.to_string());
        let stderr = self.drained_stderr().join("\n");
        format!("{error}; {ended}; {stderr}").into()
    }

    fn reach_ready(&mut self, mut command: Command) -> Result<String, Box<dyn Error>> {
        let mut child = command.spawn()?;
        let stdin = child.stdin.take().ok_or("kyckr has no stdin")?;
        let stdout = child.stdout.take().ok_or("kyckr has no stdout")?;
        let stderr = child.stderr.take().ok_or("kyckr has no stderr")?;
        self.stderr = Some(Self::lines(stderr));
        self.child = Some(child);
        let connection = self.connection.insert(FakeLauncher::attach(stdin, stdout)?);
        let _hello = connection.receive()?;
        connection.ready()?;
        for _ in 0..Self::MESSAGE_LIMIT {
            let event = connection.receive_event()?;
            if event.state == ProductState::Ready {
                return Ok(event.address.ok_or("the ready event has no address")?);
            }
        }
        Err("kyckr never reported ready".into())
    }

    fn lines(stream: impl Read + Send + 'static) -> Receiver<String> {
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let _sent = sender.send(line);
            }
        });
        lines
    }

    fn connection(&mut self) -> Result<&mut LauncherConnection, Box<dyn Error>> {
        Ok(self.connection.as_mut().ok_or("kyckr was not started")?)
    }

    #[cfg(unix)]
    fn pid(&self) -> Result<u32, Box<dyn Error>> {
        Ok(self.child.as_ref().ok_or("kyckr was not started")?.id())
    }

    fn secret(&self) -> Result<String, Box<dyn Error>> {
        let record = Self::find(self.home.path(), Self::RECORD_FILE)?;
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(record)?)?;
        Ok(value["secret"]
            .as_str()
            .ok_or("the record has no secret")?
            .to_owned())
    }

    fn find(folder: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
        let mut pending = vec![folder.to_path_buf()];
        while let Some(next) = pending.pop() {
            for entry in std::fs::read_dir(&next)? {
                let path = entry?.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.file_name().is_some_and(|found| found == name) {
                    return Ok(path);
                }
            }
        }
        Err(format!("no {name} under {}", folder.display()).into())
    }

    fn get(address: &str, path: &str, secret: &str) -> Result<(u16, String), Box<dyn Error>> {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(Self::HTTP_SECONDS)))?;
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{}: {secret}\r\nConnection: close\r\n\r\n",
            Self::SECRET_HEADER
        )?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        let code = answer
            .split_whitespace()
            .nth(1)
            .ok_or("no status line")?
            .parse()?;
        let body = answer
            .split_once("\r\n\r\n")
            .map(|(_head, body)| body.to_owned())
            .unwrap_or_default();
        Ok((code, body))
    }

    fn wait_for_stderr(&mut self, text: &str) -> TestResult {
        let limit = Duration::from_secs(Self::LOG_SECONDS);
        let started = Instant::now();
        while !self.seen.iter().any(|line| line.contains(text)) {
            let lines = self.stderr.as_ref().ok_or("kyckr was not started")?;
            let line = lines
                .recv_timeout(limit.saturating_sub(started.elapsed()))
                .map_err(|_| format!("kyckr did not print {text:?}: {:?}", self.seen))?;
            self.seen.push(line);
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<Stopped, Box<dyn Error>> {
        self.connection()?.shutdown(Self::GRACE_MS)?;
        let exited = self.exit_within(Duration::from_secs(Self::EXIT_SECONDS))?;
        let connection = self.connection()?;
        while connection.receive().is_ok() {}
        let stdout = connection.all_lines();
        let stderr = self.drained_stderr();
        Ok((exited, stdout, stderr))
    }

    fn exit_within(&mut self, limit: Duration) -> Result<ExitStatus, Box<dyn Error>> {
        let child = self.child.as_mut().ok_or("kyckr was not started")?;
        let started = Instant::now();
        while started.elapsed() < limit {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("kyckr did not exit after shutdown".into())
    }

    fn drained_stderr(&mut self) -> Vec<String> {
        let limit = Duration::from_secs(Self::DRAIN_SECONDS);
        let started = Instant::now();
        if let Some(lines) = self.stderr.as_ref() {
            while let Ok(line) = lines.recv_timeout(limit.saturating_sub(started.elapsed())) {
                self.seen.push(line);
            }
        }
        self.seen.clone()
    }

    fn not_protocol(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter(|line| LauncherLine::decode(line).is_err())
            .cloned()
            .collect()
    }

    fn starts_with_hello(lines: &[String]) -> bool {
        lines
            .first()
            .and_then(|line| LauncherLine::decode(line).ok())
            .is_some_and(|message| matches!(message, LauncherMessage::Hello(_)))
    }

    #[cfg(unix)]
    fn children(pid: u32) -> Result<Vec<u32>, Box<dyn Error>> {
        let tree = crate::process_tree::ProcessTree::with_descendants(pid)?;
        Ok(tree.get(1..).unwrap_or_default().to_vec())
    }

    #[cfg(unix)]
    fn left_running(children: &[u32]) -> Result<Vec<u32>, Box<dyn Error>> {
        crate::process_tree::ProcessTree::left_running(
            children,
            Duration::from_secs(Self::EXIT_SECONDS),
        )
    }
}

impl Drop for LinkedBackend {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut()
            && matches!(child.try_wait(), Ok(None))
        {
            let _killed = child.kill();
            let _waited = child.wait();
        }
    }
}

#[cfg(unix)]
struct ProbeWrapper;

#[cfg(unix)]
impl ProbeWrapper {
    const SCRIPT: &'static str = "python-probe-wrapper";
    const RECORD: &'static str = "probe-stdin.txt";
    const PYTHON: &'static str = "python3";
    const EXECUTABLE: &'static str = "import sys; print(sys.executable)";
    const SCRIPT_MODE: u32 = 0o755;
    const PIPE: &'static str = "pipe";
    const OTHER: &'static str = "other";

    fn install(folder: &Path) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt as _;
        let python = Self::python()?;
        let script = folder.join(Self::SCRIPT);
        let record = folder.join(Self::RECORD);
        std::fs::write(&script, Self::text(&python, &record))?;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(Self::SCRIPT_MODE))?;
        Ok((script, record))
    }

    fn python() -> Result<String, Box<dyn Error>> {
        let output = Command::new(Self::PYTHON)
            .args(["-c", Self::EXECUTABLE])
            .stdin(Stdio::null())
            .output()?;
        let path = String::from_utf8(output.stdout)?.trim().to_owned();
        if path.is_empty() {
            return Err("python3 named no executable".into());
        }
        Ok(path)
    }

    fn text(python: &str, record: &Path) -> String {
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"-I\" ] && [ \"$2\" = \"-B\" ] && [ \"$3\" = \"-c\" ]; then\n  if [ -p /dev/stdin ]; then echo {} >> '{}'; else echo {} >> '{}'; fi\nfi\nexec '{python}' \"$@\"\n",
            Self::PIPE,
            record.display(),
            Self::OTHER,
            record.display(),
        )
    }

    fn records(record: &Path) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(std::fs::read_to_string(record)?
            .lines()
            .map(str::to_owned)
            .collect())
    }
}

#[test]
fn handler_calls_under_the_link_write_only_protocol_lines_to_stdout() -> TestResult {
    let mut backend = LinkedBackend::new(&[
        (
            LinkedBackend::JAVASCRIPT_PATH,
            LinkedBackend::JAVASCRIPT_CONTROLLER,
        ),
        (LinkedBackend::PYTHON_PATH, LinkedBackend::PYTHON_CONTROLLER),
    ])?;
    let address = backend.start(backend.command())?;
    let secret = backend.secret()?;
    let script = LinkedBackend::get(&address, LinkedBackend::JAVASCRIPT_ROUTE, &secret)?;
    let python = LinkedBackend::get(&address, LinkedBackend::PYTHON_ROUTE, &secret)?;
    backend.wait_for_stderr(LinkedBackend::JAVASCRIPT_LOG)?;
    backend.wait_for_stderr(LinkedBackend::PYTHON_LOG)?;
    #[cfg(unix)]
    let children = LinkedBackend::children(backend.pid()?)?;
    let (exited, stdout, _stderr) = backend.stop()?;
    assert_eq!(script.0, 200, "{}", script.1);
    assert!(
        script.1.contains(LinkedBackend::JAVASCRIPT_ANSWER),
        "{}",
        script.1
    );
    assert_eq!(python.0, 200, "{}", python.1);
    assert!(
        python.1.contains(LinkedBackend::PYTHON_ANSWER),
        "{}",
        python.1
    );
    assert_eq!(exited.code(), Some(0), "{exited}");
    assert!(LinkedBackend::starts_with_hello(&stdout), "{stdout:?}");
    assert!(
        LinkedBackend::not_protocol(&stdout).is_empty(),
        "{:?}",
        LinkedBackend::not_protocol(&stdout)
    );
    #[cfg(unix)]
    {
        let left = LinkedBackend::left_running(&children)?;
        assert!(left.is_empty(), "children left running: {left:?}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_start_that_fails_shows_the_exit_code_and_the_message_of_kyckr() -> TestResult {
    let mut backend =
        LinkedBackend::new(&[(LinkedBackend::PYTHON_PATH, LinkedBackend::PYTHON_CONTROLLER)])?;
    let missing = backend.home.path().join(LinkedBackend::MISSING_PROGRAM);
    ApplicationSettings::set_runtime(
        backend.workspace.path(),
        ApplicationSettings::PYTHON,
        &missing,
    )?;
    let failure = backend
        .start(backend.command())
        .err()
        .ok_or("kyckr started without its Python runtime")?
        .to_string();
    assert!(
        failure.contains(LinkedBackend::MISSING_PROGRAM_CODE),
        "{failure}"
    );
    assert!(failure.contains("exit status: 1"), "{failure}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn runtime_probes_under_the_link_get_no_standard_input() -> TestResult {
    let mut backend =
        LinkedBackend::new(&[(LinkedBackend::PYTHON_PATH, LinkedBackend::PYTHON_CONTROLLER)])?;
    let (script, record) = ProbeWrapper::install(backend.home.path())?;
    ApplicationSettings::set_runtime(
        backend.workspace.path(),
        ApplicationSettings::PYTHON,
        &script,
    )?;
    let _address = backend.start(backend.command())?;
    let (exited, stdout, _stderr) = backend.stop()?;
    let probes = ProbeWrapper::records(&record)?;
    assert!(!probes.is_empty(), "the Python runtime probe never ran");
    assert!(
        probes.iter().all(|probe| probe == ProbeWrapper::OTHER),
        "a runtime probe got the launcher's standard input: {probes:?}"
    );
    assert_eq!(exited.code(), Some(0), "{exited}");
    assert!(
        LinkedBackend::not_protocol(&stdout).is_empty(),
        "{:?}",
        LinkedBackend::not_protocol(&stdout)
    );
    Ok(())
}
