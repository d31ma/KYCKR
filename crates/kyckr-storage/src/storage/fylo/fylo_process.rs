use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::OptionFuture;
use serde_json::Value;
use tokio::process::Child;

use super::FyloError;
use super::fylo_input::FyloInput;
use super::fylo_pipes::FyloPipes;
use super::interruption::Interruption;
use super::request_watch::RequestWatch;
use super::stderr_tail::StderrTail;

pub(super) struct FyloProcess {
    child: Child,
    pipes: FyloPipes,
    interruption: Option<Interruption>,
    stderr: Option<StderrTail>,
}

impl FyloProcess {
    pub(super) const EXIT_GRACE: Duration = Duration::from_secs(1);
    pub(super) const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);
    const SHUTDOWN: &'static str = "shutdown";
    const UNKNOWN_OPERATION: &'static str = "unknown";

    pub(super) fn spawn(root: &Path) -> Result<Self, FyloError> {
        let mut child = tokio::process::Command::new(crate::StorageProgram::name())
            .args(["exec", "--loop", "--root"])
            .arg(root)
            .args([
                "--max-request-bytes",
                "1048576",
                "--max-response-bytes",
                "8388608",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| FyloError::program_missing())?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| FyloError::protocol("BYCKR stdin is unavailable."))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| FyloError::protocol("BYCKR stdout is unavailable."))?;
        let stderr = child
            .stderr
            .take()
            .map(|stderr| StderrTail::follow(stderr, root));
        Ok(Self {
            child,
            pipes: FyloPipes::new(stdin, stdout),
            interruption: None,
            stderr,
        })
    }

    pub(super) async fn handshake(&mut self, request: &Value) -> Result<Value, FyloError> {
        self.pipes.request(request).await
    }

    pub(super) async fn request(
        &mut self,
        operation: &str,
        request: &Value,
        startup: bool,
    ) -> Result<Value, FyloError> {
        let watch = RequestWatch::start(self.pipes.input(), &mut self.interruption, operation);
        let answer = self.pipes.request_waiting(request, startup).await;
        watch.finish(&answer);
        answer
    }

    pub(super) fn input(&self) -> Arc<FyloInput> {
        self.pipes.input()
    }

    pub(super) async fn close(mut self, closed: Instant) {
        self.interruption
            .get_or_insert_with(|| Interruption::new(Self::SHUTDOWN))
            .mark_stopping_at(closed);
        self.stop_within(Self::SHUTDOWN_GRACE).await;
    }

    pub(super) fn must_stop(&self) -> bool {
        self.interruption.is_some()
    }

    pub(super) async fn wait_for_exit(&mut self) {
        self.stop_within(Self::EXIT_GRACE).await;
    }

    async fn stop_within(&mut self, grace: Duration) {
        let started = Instant::now();
        self.pipes.input().close();
        let status = self.exit_within(self.grace_left(grace)).await;
        let ended_well = status.is_some_and(|status| status.success());
        self.kill_unless(status.is_some()).await;
        let waited = started.elapsed();
        self.interruption
            .iter()
            .for_each(|interruption| interruption.report_stopped(waited));
        self.report_errors_unless(ended_well).await;
    }

    async fn report_errors_unless(&mut self, ended_well: bool) {
        if ended_well {
            return;
        }
        let operation = self
            .interruption
            .as_ref()
            .map_or(Self::UNKNOWN_OPERATION, Interruption::operation);
        OptionFuture::from(self.stderr.as_mut().map(|tail| tail.report(operation))).await;
    }

    fn grace_left(&self, grace: Duration) -> Duration {
        let since_stop = self
            .interruption
            .as_ref()
            .map_or(Duration::ZERO, Interruption::time_since_stop);
        grace.saturating_sub(since_stop)
    }

    async fn exit_within(&mut self, grace: Duration) -> Option<ExitStatus> {
        let pipes = &mut self.pipes;
        let child = &mut self.child;
        let exit = async {
            pipes.drain().await;
            child.wait().await
        };
        let waited = tokio::time::timeout(grace, exit).await.ok();
        waited.and_then(Result::ok)
    }

    async fn kill_unless(&mut self, exited: bool) {
        if exited {
            return;
        }
        let state = Self::process_state(self.child.id());
        self.interruption
            .iter_mut()
            .for_each(|interruption| interruption.mark_killed(state.clone()));
        let _already_exited = self.child.start_kill();
        let _exit_status_is_not_needed = self.child.wait().await;
    }

    #[cfg(target_os = "linux")]
    fn process_state(id: Option<u32>) -> Option<String> {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", id?)).ok()?;
        let (_name, rest) = stat.rsplit_once(')')?;
        rest.split_whitespace().next().map(str::to_owned)
    }

    #[cfg(not(target_os = "linux"))]
    fn process_state(_id: Option<u32>) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::path::Path;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use super::super::rows_of;
    use super::{FyloProcess, Interruption};

    fn fylo_runs_here() -> bool {
        let available = std::process::Command::new(crate::StorageProgram::name())
            .arg("version")
            .output()
            .is_ok_and(|output| output.status.success());
        assert!(
            available || !crate::storage::test_requirements::TestRequirements::storage(),
            "byckr binary is required on this runner"
        );
        available
    }

    async fn started(root: &Path) -> FyloProcess {
        let mut process = FyloProcess::spawn(root).ok().expect("byckr starts");
        process
            .handshake(&json!({"op": "handshake"}))
            .await
            .ok()
            .expect("handshake");
        let create = json!({"op": "createCollection", "collection": "hd-events"});
        process
            .request("createCollection", &create, true)
            .await
            .ok()
            .expect("collection");
        process
    }

    async fn drop_a_write_before_its_answer(process: &mut FyloProcess) {
        let write = json!({"op": "putData", "collection": "hd-events", "data": {"n": 1}});
        drop_before_its_answer(process, &write).await;
    }

    async fn drop_before_its_answer(process: &mut FyloProcess, write: &Value) {
        let request = process.request("putData", write, false);
        tokio::select! {
            biased;
            _answered = request => panic!("byckr answered before the first poll ended"),
            () = std::future::ready(()) => {}
        }
    }

    fn reopen_limit() -> Duration {
        if cfg!(windows) {
            return Duration::from_mins(3);
        }
        Duration::from_secs(20)
    }

    async fn answer(process: &mut FyloProcess, request: &Value) -> Value {
        let operation = request["op"].as_str().expect("operation");
        process
            .request(operation, request, true)
            .await
            .ok()
            .expect("byckr answers")
    }

    fn stop_path(process: &FyloProcess) -> Option<&'static str> {
        process.interruption.as_ref().map(Interruption::stop_path)
    }

    async fn stored_documents(root: &Path) -> usize {
        let mut process = FyloProcess::spawn(root).ok().expect("second byckr");
        let find = json!({"op": "findDocs", "collection": "hd-events", "query": {}});
        let answer: Value = process
            .request("findDocs", &find, false)
            .await
            .ok()
            .expect("find");
        let rows = rows_of(answer, "id").expect("rows");
        process.close(Instant::now()).await;
        rows.len()
    }

    #[tokio::test]
    async fn closing_the_input_lets_fylo_finish_the_write_and_exit() {
        if !fylo_runs_here() {
            return;
        }
        let directory = tempfile::tempdir().expect("root");
        let root = std::fs::canonicalize(directory.path()).expect("canonical root");
        let mut process = started(&root).await;
        let first = json!({"op": "putData", "collection": "hd-events", "data": {"n": 0}});
        answer(&mut process, &first).await;
        drop_a_write_before_its_answer(&mut process).await;
        assert!(process.must_stop());
        let started = Instant::now();
        process.wait_for_exit().await;
        assert_eq!(stop_path(&process), Some("closed"));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(stored_documents(&root).await, 2);
    }

    #[tokio::test]
    async fn a_fylo_killed_during_a_write_leaves_a_root_the_next_process_opens() {
        if !fylo_runs_here() {
            return;
        }
        let directory = tempfile::tempdir().expect("root");
        let root = std::fs::canonicalize(directory.path()).expect("canonical root");
        let mut process = started(&root).await;
        answer(
            &mut process,
            &json!({"op": "putData", "collection": "hd-events", "data": {"n": 0}}),
        )
        .await;
        answer(
            &mut process,
            &json!({"op": "createCollection", "collection": "hd-others"}),
        )
        .await;
        let first_write = json!({"op": "putData", "collection": "hd-others", "data": {"n": 1}});
        drop_before_its_answer(&mut process, &first_write).await;
        process.kill_unless(false).await;
        let reopened = Instant::now();
        let mut next = FyloProcess::spawn(&root).ok().expect("next byckr");
        let found = answer(
            &mut next,
            &json!({"op": "findDocs", "collection": "hd-events", "query": {}}),
        )
        .await;
        assert_eq!(rows_of(found, "id").expect("rows").len(), 1);
        answer(
            &mut next,
            &json!({"op": "putData", "collection": "hd-others", "data": {"n": 2}}),
        )
        .await;
        assert!(
            reopened.elapsed() < reopen_limit(),
            "{:?}",
            reopened.elapsed()
        );
        next.close(Instant::now()).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_fylo_that_does_not_exit_is_killed_after_one_second() {
        if !fylo_runs_here() {
            return;
        }
        let directory = tempfile::tempdir().expect("root");
        let root = std::fs::canonicalize(directory.path()).expect("canonical root");
        let mut process = started(&root).await;
        let process_id = process.child.id().expect("running byckr").to_string();
        let paused = std::process::Command::new("kill")
            .args(["-STOP", &process_id])
            .status()
            .expect("kill -STOP");
        assert!(paused.success());
        drop_a_write_before_its_answer(&mut process).await;
        let started = Instant::now();
        process.wait_for_exit().await;
        assert_eq!(stop_path(&process), Some("killed"));
        assert!(started.elapsed() >= Duration::from_millis(900));
    }
}
