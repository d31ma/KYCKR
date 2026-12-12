use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::handler_log_lines::LogCase;
use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::time::Duration;

struct ServedLogs {
    project: BackendProject,
}

impl ServedLogs {
    const LATE_ROUTE: &'static str = "/late";
    const LATE_PATH: &'static str = "server/controllers/LateController.js";
    const LATE: &'static str = "@RequestRoute('/late')\n@Public\nexport class LateController {\n  static _DELAY_MS = 200\n\n  /** @returns {string[]} */\n  @GetRoute\n  getLate() {\n    setTimeout(() => YonLog.info('after the answer', { late: true }), LateController._DELAY_MS)\n    return ['ok']\n  }\n}\n";
    const ANSWER: &'static str = "[\"ok\"]";
    const PROFILE_SETTING: &'static str = "YON_PROFILE";
    const LOG_LINE_SECONDS: u64 = 10;
    const OWNER_ONLY: u32 = 0o600;

    fn javascript_usable() -> bool {
        HandlerToolchain::checked(LogCase::JAVASCRIPT.program, LogCase::JAVASCRIPT.flag)
    }

    fn new() -> Result<Self, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(&LogCase::JAVASCRIPT.entry(), LogCase::JAVASCRIPT.controller)?;
        project.write(Self::LATE_PATH, Self::LATE)?;
        Ok(Self { project })
    }

    fn served(&self) -> Result<(RunningBackend, String), Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt as _;
        let key = self.project.key_file(BackendProject::VALID_KEY)?;
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(Self::OWNER_ONLY))?;
        let key_text = key.to_string_lossy().into_owned();
        let mut command = self.project.command(&["--key-file", key_text.as_str()]);
        command
            .env_remove(LogCase::LEVEL_SETTING)
            .env_remove(Self::PROFILE_SETTING);
        RunningBackend::ready(command)
    }

    fn requested(&self, path: &str) -> Result<(u16, String, String), Box<dyn Error>> {
        let (mut backend, address) = self.served()?;
        let (status, body) =
            ControlledBackend::get(&address, path, Some(BackendProject::VALID_KEY))?;
        backend.wait_for(
            HandlerProject::LOG_EVENT,
            Duration::from_secs(Self::LOG_LINE_SECONDS),
        )?;
        RunningBackend::terminate(backend.pid());
        let _exited = backend.exit_within(Duration::from_secs(RunningBackend::STOP_SECONDS))?;
        Ok((status, body, backend.all_lines().join("\n")))
    }
}

#[test]
fn kyckr_serve_writes_log_lines_to_its_own_standard_error() -> TestResult {
    if !ServedLogs::javascript_usable() {
        return Ok(());
    }
    let served = ServedLogs::new()?;
    let (status, body, stderr) = served.requested(LogCase::ROUTE)?;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, ServedLogs::ANSWER);
    let logs = HandlerProject::events(&stderr);
    assert_eq!(logs.len(), 1, "{stderr}");
    assert_eq!(logs[0]["message"], "slow upstream");
    assert_eq!(logs[0]["route"], LogCase::ROUTE);
    assert_eq!(logs[0]["handler"], LogCase::JAVASCRIPT.entry());
    Ok(())
}

#[test]
fn a_log_line_written_after_the_answer_is_still_reported_with_its_route() -> TestResult {
    if !ServedLogs::javascript_usable() {
        return Ok(());
    }
    let served = ServedLogs::new()?;
    let (status, body, stderr) = served.requested(ServedLogs::LATE_ROUTE)?;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, ServedLogs::ANSWER);
    let logs = HandlerProject::events(&stderr);
    assert_eq!(logs.len(), 1, "{stderr}");
    assert_eq!(logs[0]["message"], "after the answer");
    assert_eq!(logs[0]["route"], ServedLogs::LATE_ROUTE);
    assert_eq!(logs[0]["handler"], ServedLogs::LATE_PATH);
    Ok(())
}
