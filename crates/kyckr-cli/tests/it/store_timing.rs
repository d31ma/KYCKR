#![allow(clippy::expect_used)]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub(crate) struct TimedProject {
    workspace: tempfile::TempDir,
    home: tempfile::TempDir,
}

pub(crate) struct RunningServer {
    pub(crate) child: Child,
    lines: Receiver<String>,
    seen: Vec<String>,
    address: String,
    secret: String,
}

impl TimedProject {
    const READY_SECONDS: u64 = 120;
    const DRAIN_SECONDS: u64 = 5;
    const READY: &'static str = "ready at ";
    const RECORD_FILE: &'static str = "backend.json";
    const SECRET_HEADER: &'static str = "x-yckr-backend-secret";
    const ENGINE_ROOT: &'static str = "engine-root";
    const PROFILE_OPTION: &'static str = "--profile";
    #[cfg(target_os = "macos")]
    const CACHE_BASE: &'static str = "Library/Caches";
    #[cfg(all(unix, not(target_os = "macos")))]
    const CACHE_BASE: &'static str = ".cache";
    #[cfg(unix)]
    const CACHE_BASE_MODE: u32 = 0o700;
    const CONTROLLER: &'static str = r#"from typing import Annotated

@request_route("/events")
@public
class EventsController:
    data_source: Annotated[DataSource, needs]

    @get_route
    def get_events(self) -> dict[str, object]:
        created = self.data_source.collection_exists("hd-events")
        return {"exists": created}
"#;

    const WRITER: &'static str = r#"from typing import Annotated

@request_route("/writes")
@public
class WritesController:
    data_source: Annotated[DataSource, needs]

    @get_route
    def get_writes(self) -> dict[str, object]:
        saved = self.data_source.insert("hd-events", {"kind": "deploy"})
        return {"saved": saved}
"#;

    fn new(settings: &serde_json::Value) -> Self {
        let project = Self::empty();
        let mut datasource = serde_json::json!({"driver": "byckr", "url": project.root_url()});
        for (key, value) in settings.as_object().expect("datasource settings") {
            datasource[key] = value.clone();
        }
        let application = serde_json::json!({ "datasource": datasource });
        project.write("server/application.json", &application.to_string());
        project
    }

    fn like_mesail_lambda() -> Self {
        let project = Self::empty();
        project.write("server/application.json", "{}");
        let lambda = serde_json::json!({
            "server": { "host": "127.0.0.1" },
            "datasource": { "driver": "byckr", "url": project.root_url() }
        });
        project.write("server/application.lambda.json", &lambda.to_string());
        project
    }

    fn empty() -> Self {
        let project = Self::without_controllers();
        project.write("server/controllers/EventsController.py", Self::CONTROLLER);
        project.write("server/controllers/WritesController.py", Self::WRITER);
        project
    }

    pub(crate) fn without_controllers() -> Self {
        let workspace = tempfile::tempdir().expect("workspace");
        let home = tempfile::tempdir().expect("home");
        std::fs::create_dir_all(workspace.path().join(Self::ENGINE_ROOT)).expect("engine root");
        let project = Self { workspace, home };
        project.prepare_home();
        project
    }

    #[cfg(unix)]
    fn prepare_home(&self) {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(Self::CACHE_BASE_MODE)
            .create(self.home.path().join(Self::CACHE_BASE))
            .expect("cache base");
    }

    #[cfg(windows)]
    fn prepare_home(&self) {
        std::fs::create_dir_all(self.home.path()).expect("home");
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) {
        let path = self.project().join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("fixture");
    }

    fn project(&self) -> PathBuf {
        self.workspace.path().join("project")
    }

    fn root(&self) -> PathBuf {
        std::fs::canonicalize(self.workspace.path().join(Self::ENGINE_ROOT)).expect("engine root")
    }

    fn root_url(&self) -> String {
        let url = self.root().display().to_string().replace('\\', "/");
        url.strip_prefix("//?/").unwrap_or(&url).to_owned()
    }

    fn engine_command() -> Command {
        Command::new(kyckr::StorageProgram::name())
    }

    fn hold_root(&self) -> Child {
        let mut holder = Self::engine_command()
            .args(["exec", "--loop", "--root"])
            .arg(self.root())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("second engine loop");
        let request = r#"{"op":"createCollection","collection":"hd-events"}"#;
        writeln!(holder.stdin.as_mut().expect("input"), "{request}").expect("request");
        let mut answer = String::new();
        BufReader::new(holder.stdout.as_mut().expect("output"))
            .read_line(&mut answer)
            .expect("answer");
        assert!(answer.contains(r#""ok":true"#), "{answer}");
        holder
    }

    fn command(&self, profile: Option<&str>) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .arg("serve")
            .arg(self.project())
            .env("HOME", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .env_remove("XDG_RUNTIME_DIR")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(profile) = profile {
            command.arg(Self::PROFILE_OPTION).arg(profile);
        }
        crate::windows_egress::WindowsEgress::proxied_where_unconfinable(
            &mut command,
            &self.project(),
        )
        .expect("proxy enforcement on Windows");
        RunningServer::allow_a_clean_stop(&mut command);
        command
    }

    pub(crate) fn start(&self, profile: Option<&str>) -> RunningServer {
        let mut child = self.command(profile).spawn().expect("kyckr serve");
        let stderr = child.stderr.take().expect("stderr");
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _sent = sender.send(line);
            }
        });
        let mut server = RunningServer {
            child,
            lines,
            seen: Vec::new(),
            address: String::new(),
            secret: String::new(),
        };
        let ready = server.wait_for(Self::READY);
        server.address = Self::address_of(&ready);
        server.secret = self.secret();
        server
    }

    fn start_and_get(&self, profile: Option<&str>) -> (String, String) {
        let mut server = self.start(profile);
        let answer = server.get("/events");
        server.stop();
        (answer, server.finish())
    }

    fn address_of(ready: &str) -> String {
        ready
            .split(Self::READY)
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .expect("the ready line names the address")
            .trim()
            .to_owned()
    }

    fn secret(&self) -> String {
        let record = Self::find(self.home.path(), Self::RECORD_FILE);
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(record).expect("record")).expect("record json");
        value["secret"].as_str().expect("record secret").to_owned()
    }

    fn find(folder: &Path, name: &str) -> PathBuf {
        let mut pending = vec![folder.to_path_buf()];
        while let Some(next) = pending.pop() {
            for entry in std::fs::read_dir(&next).expect("folder") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.file_name().is_some_and(|found| found == name) {
                    return path;
                }
            }
        }
        panic!("no {name} under {}", folder.display());
    }

    fn events(stderr: &str, name: &str) -> Vec<serde_json::Value> {
        stderr
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|event| event["event"] == name)
            .collect()
    }

    fn available(program: &str) -> bool {
        let found = Command::new(program)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success());
        assert!(
            found || !crate::test_requirements::TestRequirements::storage(),
            "{program} is required on this runner"
        );
        found
    }

    fn tools_available() -> bool {
        Self::available(kyckr::StorageProgram::name()) && Self::available(Self::python())
    }

    fn python() -> &'static str {
        if cfg!(windows) { "python" } else { "python3" }
    }

    fn assert_slow_line_after_a_held_root(stderr: &str) {
        let slow = Self::events(stderr, "handler.storage_slow");
        assert_eq!(slow.len(), 1, "{stderr}");
        let line = &slow[0];
        assert_eq!(line["datasource"], "byckr", "{line}");
        assert_eq!(line["operation"], "document.collectionExists", "{line}");
        assert_eq!(line["collection"], serde_json::Value::Null, "{line}");
        assert!(line["startup_ms"].as_u64().is_some(), "{line}");
        assert_eq!(line["result"], "KY2160", "{line}");
        assert!(
            line["request_id"].as_str().is_some_and(|id| !id.is_empty()),
            "{line}"
        );
        let waited = line["wait_ms"].as_u64().expect("wait_ms");
        let called = line["call_ms"].as_u64().expect("call_ms");
        assert!(waited >= 1_500, "{line}");
        assert!(called < waited, "{line}");
    }
}

impl RunningServer {
    const STOP_LIMIT: Duration = Duration::from_secs(30);
    const STOP_POLL: Duration = Duration::from_millis(50);
    const SOCKET_KEY: &'static str = "dGhlIHNhbXBsZSBub25jZQ==";

    fn stop(&mut self) {
        self.ask_to_stop();
        assert!(
            self.exits_within(Self::STOP_LIMIT),
            "kyckr serve did not stop in time"
        );
    }

    #[cfg(unix)]
    fn allow_a_clean_stop(_command: &mut Command) {}

    #[cfg(windows)]
    fn allow_a_clean_stop(command: &mut Command) {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(crate::windows_serve::WindowsServe::NEW_PROCESS_GROUP);
    }

    #[cfg(unix)]
    fn ask_to_stop(&self) {
        assert!(Signals::send("-TERM", &self.child.id().to_string()));
    }

    #[cfg(windows)]
    fn ask_to_stop(&self) {
        crate::windows_serve::WindowsServe::send_ctrl_break_to(self.child.id())
            .expect("stop kyckr serve");
    }

    fn exits_within(&mut self, limit: Duration) -> bool {
        let started = Instant::now();
        while started.elapsed() < limit {
            if self.child.try_wait().expect("kyckr status").is_some() {
                return true;
            }
            std::thread::sleep(Self::STOP_POLL);
        }
        false
    }

    fn wait_for(&mut self, text: &str) -> String {
        let limit = Duration::from_secs(TimedProject::READY_SECONDS);
        let started = Instant::now();
        loop {
            let line = self
                .lines
                .recv_timeout(limit.saturating_sub(started.elapsed()))
                .unwrap_or_else(|_| panic!("kyckr did not print {text:?}: {:?}", self.seen));
            self.seen.push(line.clone());
            if line.contains(text) {
                return line;
            }
        }
    }

    pub(crate) fn get(&self, path: &str) -> String {
        Self::get_from(&self.address, &self.secret, path)
    }

    pub(crate) fn ask(&self, path: &str) -> TcpStream {
        Self::ask_at(&self.address, &self.secret, path)
    }

    pub(crate) fn open_socket(&self, path: &str) -> TcpStream {
        let mut stream = Self::connect(&self.address);
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\n{}: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {}\r\n\r\n",
            self.address,
            TimedProject::SECRET_HEADER,
            self.secret,
            Self::SOCKET_KEY
        );
        stream.write_all(request.as_bytes()).expect("request");
        stream
    }

    fn get_from(address: &str, secret: &str, path: &str) -> String {
        let mut stream = Self::ask_at(address, secret, path);
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answer");
        answer
    }

    fn connect(address: &str) -> TcpStream {
        let stream = TcpStream::connect(address).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(TimedProject::READY_SECONDS)))
            .expect("read timeout");
        stream
    }

    fn ask_at(address: &str, secret: &str, path: &str) -> TcpStream {
        let mut stream = Self::connect(address);
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {address}\r\n{}: {secret}\r\nConnection: close\r\n\r\n",
            TimedProject::SECRET_HEADER
        );
        stream.write_all(request.as_bytes()).expect("request");
        stream
    }

    fn finish(mut self) -> String {
        let _waited = self.child.wait();
        let limit = Duration::from_secs(TimedProject::DRAIN_SECONDS);
        let started = Instant::now();
        while let Ok(line) = self
            .lines
            .recv_timeout(limit.saturating_sub(started.elapsed()))
        {
            self.seen.push(line);
        }
        self.seen.join("\n")
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _killed = self.child.kill();
            let _reaped = self.child.wait();
        }
    }
}

#[test]
fn kyckr_serve_logs_a_slow_store_call_with_its_wait_time() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({}));
    let mut holder = project.hold_root();
    let (answer, stderr) = project.start_and_get(None);
    holder.kill().expect("stop second engine loop");
    holder.wait().expect("reap second engine loop");
    assert!(!answer.starts_with("HTTP/1.1 200"), "{answer}");
    TimedProject::assert_slow_line_after_a_held_root(&stderr);
}

#[test]
fn the_lambda_setup_of_mesail_logs_the_same_slow_line() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::like_mesail_lambda();
    let mut holder = project.hold_root();
    let (answer, stderr) = project.start_and_get(Some("lambda"));
    holder.kill().expect("stop second engine loop");
    holder.wait().expect("reap second engine loop");
    assert!(!answer.starts_with("HTTP/1.1 200"), "{answer}");
    TimedProject::assert_slow_line_after_a_held_root(&stderr);
}

#[test]
fn logcalls_writes_a_line_for_every_store_call() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({"logcalls": true}));
    let (answer, stderr) = project.start_and_get(None);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}\n{stderr}");
    let calls = TimedProject::events(&stderr, "handler.storage_call");
    assert_eq!(calls.len(), 1, "{stderr}");
    assert_eq!(calls[0]["operation"], "document.collectionExists");
    assert_eq!(calls[0]["result"], "ok");
    assert!(
        TimedProject::events(&stderr, "handler.storage_slow").is_empty(),
        "{stderr}"
    );
}

#[test]
fn a_fast_store_call_writes_no_line_by_default() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({}));
    let (answer, stderr) = project.start_and_get(None);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}\n{stderr}");
    assert!(
        TimedProject::events(&stderr, "handler.storage_slow").is_empty(),
        "{stderr}"
    );
    assert!(
        TimedProject::events(&stderr, "handler.storage_call").is_empty(),
        "{stderr}"
    );
}

#[test]
fn a_bad_slowcall_setting_stops_the_store() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({"slowcall": 0}));
    let output = project.command(None).output().expect("kyckr serve");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("slowcall"), "{stderr}");
}

#[cfg(unix)]
struct Signals;

#[cfg(unix)]
impl Signals {
    const STOPPED_EVENT: &'static str = "storage.fylo_process_stopped";

    fn send(signal: &str, process_id: &str) -> bool {
        Command::new("kill")
            .args([signal, process_id])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn engine_of(root: &Path) -> Option<String> {
        let output = Command::new("pgrep")
            .arg("-f")
            .arg(format!(
                "{} exec --loop --root {}",
                kyckr::StorageProgram::name(),
                root.display()
            ))
            .output()
            .expect("pgrep");
        let ids = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        ids.lines().next().map(str::to_owned)
    }

    fn stored_events(root: &Path) -> usize {
        let output = TimedProject::engine_command()
            .args([
                "exec",
                "--request",
                r#"{"op":"findDocs","collection":"hd-events","query":{}}"#,
                "--root",
            ])
            .arg(root)
            .output()
            .expect("engine findDocs");
        let answer: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("engine answer");
        let result = &answer["result"];
        let items = result.get("items").unwrap_or(result);
        items.as_object().map_or(0, serde_json::Map::len)
    }

    fn create_collection(root: &Path) {
        let created = TimedProject::engine_command()
            .args([
                "exec",
                "--request",
                r#"{"op":"createCollection","collection":"hd-events"}"#,
                "--root",
            ])
            .arg(root)
            .output()
            .expect("engine createCollection");
        assert!(created.status.success(), "{created:?}");
    }

    fn assert_closed_at_shutdown(stderr: &str) {
        let stopped = TimedProject::events(stderr, Self::STOPPED_EVENT);
        assert_eq!(stopped.len(), 1, "{stderr}");
        assert_eq!(stopped[0]["operation"], "shutdown", "{stderr}");
        assert_eq!(stopped[0]["stop"], "closed", "{stderr}");
    }
}

#[cfg(unix)]
#[test]
fn sigterm_closes_an_idle_storage_engine_and_kyckr_exits() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({}));
    let mut server = project.start(None);
    let answer = server.get("/events");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let engine = Signals::engine_of(&project.root()).expect("kyckr started the engine");
    assert!(Signals::send("-TERM", &server.child.id().to_string()));
    assert!(
        server.exits_within(Duration::from_secs(3)),
        "kyckr exits after SIGTERM"
    );
    let stderr = server.finish();
    Signals::assert_closed_at_shutdown(&stderr);
    assert!(!Signals::send("-0", &engine), "the engine has exited");
}

#[cfg(unix)]
#[test]
fn sigterm_during_a_write_keeps_the_write_and_kyckr_exits() {
    if !TimedProject::tools_available() {
        return;
    }
    let project = TimedProject::new(&serde_json::json!({}));
    Signals::create_collection(&project.root());
    let mut server = project.start(None);
    let answer = server.get("/events");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let engine = Signals::engine_of(&project.root()).expect("kyckr started the engine");
    assert!(Signals::send("-STOP", &engine));
    let address = server.address.clone();
    let secret = server.secret.clone();
    let writer = std::thread::spawn(move || RunningServer::get_from(&address, &secret, "/writes"));
    std::thread::sleep(Duration::from_millis(300));
    assert!(Signals::send("-TERM", &server.child.id().to_string()));
    std::thread::sleep(Duration::from_millis(300));
    assert!(Signals::send("-CONT", &engine));
    let exited = server.exits_within(Duration::from_secs(4));
    let written = writer.join().expect("writer thread");
    assert!(exited, "kyckr exits after SIGTERM");
    let stderr = server.finish();
    assert!(written.starts_with("HTTP/1.1 200"), "{written}\n{stderr}");
    Signals::assert_closed_at_shutdown(&stderr);
    assert_eq!(Signals::stored_events(&project.root()), 1, "{stderr}");
}
