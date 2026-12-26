use std::error::Error;
use std::io::{Read as _, Write as _};
use std::os::windows::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

struct ConsoleCancel;

impl ConsoleCancel {
    const NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CONTROL_C_EXIT: i32 = 0xC000_013A_u32.cast_signed();
    const CONTROLLER: &'static str = "server/controllers/SlowController.js";
    const SOURCE: &'static str = "import { writeFileSync } from 'node:fs'\n\n@RequestRoute(\"/slow\")\n@Public\nclass SlowController {\n  static _WAIT_MS = 30000\n\n  @GetRoute\n  getSlow() {\n    return this.#waited()\n  }\n\n  #waited() {\n    writeFileSync('HANDLER_REACHED_FILE', '')\n    const end = Date.now() + SlowController._WAIT_MS\n    while (Date.now() < end) {\n      Math.sqrt(end)\n    }\n    return ['late']\n  }\n}\n";
    const SCRIPT: &'static str = "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class ConsoleEvents { [DllImport(\"kernel32.dll\", SetLastError = true)] public static extern bool GenerateConsoleCtrlEvent(uint ctrlEvent, uint processGroupId); }'; if (-not [ConsoleEvents]::GenerateConsoleCtrlEvent(1, [uint32]$env:KYCKR_TEST_GROUP)) { exit 1 }\n";
    const REACHED_MARK: &'static str = "HANDLER_REACHED_FILE";
    const REACHED_FILE: &'static str = "handler-reached";
    const POLL: Duration = Duration::from_millis(20);
    const WAIT: Duration = Duration::from_mins(1);

    fn invoked() -> Result<(Child, tempfile::TempDir), Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let path = root.path().join(Self::CONTROLLER);
        std::fs::create_dir_all(path.parent().ok_or("controller folder")?)?;
        let reached = root.path().join(Self::REACHED_FILE);
        let reached = reached.to_string_lossy().replace('\\', "/");
        std::fs::write(path, Self::SOURCE.replace(Self::REACHED_MARK, &reached))?;
        let child = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["handler", "invoke", Self::CONTROLLER, "--route", "/slow"])
            .arg("--project")
            .arg(root.path())
            .creation_flags(Self::NEW_PROCESS_GROUP)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok((child, root))
    }

    fn wait_for_the_handler(child: &mut Child, project: &Path) -> Result<(), Box<dyn Error>> {
        let reached = project.join(Self::REACHED_FILE);
        let deadline = Instant::now() + Self::WAIT;
        while !reached.exists() && child.try_wait()?.is_none() && Instant::now() < deadline {
            std::thread::sleep(Self::POLL);
        }
        if reached.exists() {
            return Ok(());
        }
        child.kill()?;
        child.wait()?;
        let stderr = Self::stderr_of(child)?;
        Err(format!("the handler was not reached: {stderr}").into())
    }

    fn send_ctrl_break(group: u32) -> Result<(), Box<dyn Error>> {
        let mut shell = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", "-"])
            .env("KYCKR_TEST_GROUP", group.to_string())
            .stdin(Stdio::piped())
            .spawn()?;
        shell
            .stdin
            .take()
            .ok_or("powershell stdin")?
            .write_all(Self::SCRIPT.as_bytes())?;
        let status = shell.wait()?;
        assert!(status.success(), "GenerateConsoleCtrlEvent: {status}");
        Ok(())
    }

    fn ended(child: &mut Child) -> Result<(ExitStatus, String), Box<dyn Error>> {
        let deadline = Instant::now() + Self::WAIT;
        let mut status = child.try_wait()?;
        while status.is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            status = child.try_wait()?;
        }
        let status = status.ok_or("kyckr handler invoke did not exit")?;
        let text = Self::stderr_of(child)?;
        Ok((status, text))
    }

    fn stderr_of(child: &mut Child) -> Result<String, Box<dyn Error>> {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            pipe.read_to_string(&mut stderr)?;
        }
        Ok(stderr)
    }
}

#[test]
fn ctrl_break_during_a_handler_call_reads_as_cancelled() -> Result<(), Box<dyn Error>> {
    let (mut child, root) = ConsoleCancel::invoked()?;
    ConsoleCancel::wait_for_the_handler(&mut child, root.path())?;
    ConsoleCancel::send_ctrl_break(child.id())?;
    let (status, text) = ConsoleCancel::ended(&mut child)?;
    assert_ne!(status.code(), Some(ConsoleCancel::CONTROL_C_EXIT), "{text}");
    assert_eq!(status.code(), Some(1), "{text}");
    assert!(text.contains("KY2111"), "{text}");
    assert!(!text.contains("KY2104"), "{text}");
    Ok(())
}
