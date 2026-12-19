use std::error::Error;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub(crate) struct WindowsServe {
    workspace: tempfile::TempDir,
    home: tempfile::TempDir,
    child: Option<Child>,
    lines: Option<Receiver<String>>,
    seen: Vec<String>,
}

impl WindowsServe {
    pub(crate) const PRODUCTION: &'static str = "--production";
    pub(crate) const READY: &'static str = "ready at ";
    pub(crate) const FAILURE: &'static str = "error[";
    pub(crate) const CONTROL_C_EXIT: i32 = 0xC000_013A_u32.cast_signed();
    pub(crate) const WAIT: Duration = Duration::from_mins(2);
    pub(crate) const EARLY_STOP: Duration = Duration::from_millis(1_500);
    pub(crate) const SETTLE: Duration = Duration::from_secs(5);
    const CONTROLLER_PATH: &'static str = "server/controllers/ItemsController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/items')\n@Public\nexport class ItemsController {\n  /** @returns {string[]} */\n  @GetRoute\n  getItems() {\n    return ['ok']\n  }\n}\n";
    pub(crate) const NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const GROUP_VARIABLE: &'static str = "KYCKR_TEST_GROUP";
    const SCRIPT: &'static str = "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class ConsoleEvents { [DllImport(\"kernel32.dll\", SetLastError = true)] public static extern bool GenerateConsoleCtrlEvent(uint ctrlEvent, uint processGroupId); }'; if (-not [ConsoleEvents]::GenerateConsoleCtrlEvent(1, [uint32]$env:KYCKR_TEST_GROUP)) { exit 1 }\n";
    const SHELL: &'static str = "powershell";
    const SHELL_ARGUMENTS: [&'static str; 3] = ["-NoProfile", "-NonInteractive", "-Command"];
    const READ_STANDARD_INPUT: &'static str = "-";
    const POLL: Duration = Duration::from_millis(50);
    const DRAIN_WAIT: Duration = Duration::from_secs(5);

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        let serve = Self {
            workspace: tempfile::tempdir()?,
            home: tempfile::tempdir()?,
            child: None,
            lines: None,
            seen: Vec::new(),
        };
        let controller = serve.workspace.path().join(Self::CONTROLLER_PATH);
        std::fs::create_dir_all(controller.parent().ok_or("the controller has no folder")?)?;
        std::fs::write(controller, Self::CONTROLLER)?;
        Ok(serve)
    }

    pub(crate) fn root(&self) -> &std::path::Path {
        self.workspace.path()
    }

    pub(crate) fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .arg("serve")
            .arg(self.workspace.path())
            .args(arguments)
            .env("HOME", self.home.path())
            .env("LOCALAPPDATA", self.home.path())
            .creation_flags(Self::NEW_PROCESS_GROUP)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command
    }

    pub(crate) fn start(&mut self, mut command: Command) -> Result<(), Box<dyn Error>> {
        let mut child = command.spawn()?;
        let stderr = child.stderr.take().ok_or("kyckr has no stderr")?;
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _sent = sender.send(line);
            }
        });
        self.child = Some(child);
        self.lines = Some(lines);
        Ok(())
    }

    pub(crate) fn wait_for(
        &mut self,
        text: &str,
        limit: Duration,
    ) -> Result<String, Box<dyn Error>> {
        let lines = self.lines.as_ref().ok_or("kyckr was not started")?;
        let started = Instant::now();
        while started.elapsed() < limit {
            let line = lines.recv_timeout(limit.saturating_sub(started.elapsed()))?;
            self.seen.push(line.clone());
            if line.contains(text) {
                return Ok(line);
            }
        }
        Err(format!("kyckr did not print {text:?}: {:?}", self.seen).into())
    }

    pub(crate) fn pid(&self) -> Result<u32, Box<dyn Error>> {
        Ok(self.child.as_ref().ok_or("kyckr was not started")?.id())
    }

    pub(crate) fn send_ctrl_break(&self) -> Result<(), Box<dyn Error>> {
        Self::send_ctrl_break_to(self.pid()?)
    }

    pub(crate) fn send_ctrl_break_to(group: u32) -> Result<(), Box<dyn Error>> {
        let mut shell = Command::new(Self::SHELL)
            .args(Self::SHELL_ARGUMENTS)
            .arg(Self::READ_STANDARD_INPUT)
            .env(Self::GROUP_VARIABLE, group.to_string())
            .stdin(Stdio::piped())
            .spawn()?;
        shell
            .stdin
            .take()
            .ok_or("powershell has no stdin")?
            .write_all(Self::SCRIPT.as_bytes())?;
        let status = shell.wait()?;
        if status.success() {
            return Ok(());
        }
        Err(format!("GenerateConsoleCtrlEvent failed: {status}").into())
    }

    pub(crate) fn ended(
        &mut self,
        limit: Duration,
    ) -> Result<(ExitStatus, String), Box<dyn Error>> {
        let child = self.child.as_mut().ok_or("kyckr was not started")?;
        let started = Instant::now();
        let mut status = child.try_wait()?;
        while status.is_none() && started.elapsed() < limit {
            std::thread::sleep(Self::POLL);
            status = child.try_wait()?;
        }
        let status = status.ok_or_else(|| format!("kyckr serve did not exit within {limit:?}"))?;
        self.drain();
        Ok((status, self.seen.join("\n")))
    }

    fn drain(&mut self) {
        let Some(lines) = self.lines.as_ref() else {
            return;
        };
        let started = Instant::now();
        while let Ok(line) = lines.recv_timeout(Self::DRAIN_WAIT.saturating_sub(started.elapsed()))
        {
            self.seen.push(line);
        }
    }

    pub(crate) fn children(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let filter = format!("ParentProcessId={}", self.pid()?);
        let script = format!(
            "Get-CimInstance Win32_Process -Filter '{filter}' | ForEach-Object {{ $_.ProcessId }}"
        );
        let listing = Command::new(Self::SHELL)
            .args(Self::SHELL_ARGUMENTS)
            .arg(script)
            .output()?;
        Ok(String::from_utf8_lossy(&listing.stdout)
            .lines()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect())
    }

    pub(crate) fn still_running(pids: &[String]) -> Result<Vec<String>, Box<dyn Error>> {
        let mut running = Vec::new();
        for pid in pids {
            let listing = Command::new("tasklist")
                .args(["/FI", &format!("PID eq {pid}"), "/NH"])
                .output()?;
            Self::keep_running(pid, &listing.stdout, &mut running);
        }
        Ok(running)
    }

    fn keep_running(pid: &str, listing: &[u8], running: &mut Vec<String>) {
        if String::from_utf8_lossy(listing).contains(pid) {
            running.push(pid.to_owned());
        }
    }
}

impl Drop for WindowsServe {
    fn drop(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        if matches!(child.try_wait(), Ok(None)) {
            let _killed = child.kill();
            let _reaped = child.wait();
        }
    }
}
