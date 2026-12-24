use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{fylo_is_available, fylo_store};

struct RootHolder {
    child: Child,
    _output: BufReader<ChildStdout>,
}

impl RootHolder {
    fn take(root: &Path) -> Self {
        let mut child = Command::new(crate::StorageProgram::name())
            .args(["exec", "--loop", "--root"])
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("second byckr loop");
        let mut output = BufReader::new(child.stdout.take().expect("byckr output"));
        let request = json!({"op": "createCollection", "collection": "hd-events"});
        let input = child.stdin.as_mut().expect("byckr input");
        writeln!(input, "{request}").expect("byckr request");
        let mut answer = String::new();
        output.read_line(&mut answer).expect("byckr answer");
        let answer: Value = serde_json::from_str(&answer).expect("byckr frame");
        assert_eq!(answer["ok"], json!(true), "{answer}");
        Self {
            child,
            _output: output,
        }
    }

    fn release(mut self) {
        self.child.kill().expect("stop second byckr loop");
        self.child.wait().expect("reap second byckr loop");
    }
}

impl Drop for RootHolder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fylo_runs_here() -> bool {
    let available = fylo_is_available();
    assert!(
        available || !crate::storage::test_requirements::TestRequirements::storage(),
        "byckr binary is required on this runner"
    );
    available
}

fn canonical_root(directory: &tempfile::TempDir) -> PathBuf {
    std::fs::canonicalize(directory.path()).expect("canonical root")
}

fn exists_command() -> Value {
    json!({"operation":"document","command":"collectionExists","collection":"hd-events"})
}

#[tokio::test]
async fn a_root_held_by_another_fylo_loop_waits_and_then_fails_as_before() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let holder = RootHolder::take(&root);
    let store = fylo_store(&root).await;
    let started = Instant::now();
    let answer = store.execute(&exists_command()).await;
    let waited = started.elapsed();
    let failure = answer.expect_err("a held root fails").to_string();
    assert!(
        failure.contains("KY2160") && failure.contains("BYCKR operation failed (EROOTLOCKED)."),
        "{failure}"
    );
    assert!(waited >= Duration::from_secs(2), "{waited:?}");
    holder.release();
}

#[tokio::test]
async fn a_root_released_inside_the_wait_answers_the_call() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let holder = RootHolder::take(&root);
    let store = fylo_store(&root).await;
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        holder.release();
    });
    let answer = store.execute(&exists_command()).await;
    releaser.join().expect("releaser");
    assert_eq!(answer.expect("released root answers"), json!(true));
}

#[tokio::test]
async fn a_fylo_error_other_than_a_held_root_fails_without_waiting() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = fylo_store(&root).await;
    let command =
        json!({"operation":"document","command":"insert","collection":"hd-events","value":{"n":1}});
    let failure = store
        .execute(&command)
        .await
        .expect_err("no collection")
        .to_string();
    assert!(
        failure.contains("KY2160") && !failure.contains("EROOTLOCKED"),
        "{failure}"
    );
}

#[cfg(unix)]
fn fylo_process_id(root: &Path) -> String {
    let output = Command::new("pgrep")
        .arg("-f")
        .arg(format!(
            "({}) exec --loop --root {}",
            crate::StorageProgram::NAMES.join("|"),
            root.display()
        ))
        .output()
        .expect("pgrep");
    let ids = String::from_utf8_lossy(&output.stdout);
    let id = ids.lines().next().expect("one byckr process for the root");
    id.trim().to_owned()
}

#[cfg(unix)]
fn signal(process_id: &str, signal: &str) -> bool {
    Command::new("kill")
        .args([signal, process_id])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(unix)]
#[tokio::test]
async fn a_fylo_stalled_past_the_deadline_is_stopped_before_the_next_call_starts_another() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let datasource = json!({"driver":"byckr","url":super::fylo_url(&root),"timeout":1000});
    let store = super::ManagedStorage::connect_with_deadline_factor(
        &json!({"yon":{"datasource":datasource}}),
        1,
    )
    .await
    .expect("store");
    let create =
        json!({"operation":"document","command":"createCollection","collection":"hd-events"});
    store.execute(&create).await.expect("collection");
    let stalled = fylo_process_id(&root);
    assert!(signal(&stalled, "-STOP"));
    let insert =
        json!({"operation":"document","command":"insert","collection":"hd-events","value":{"n":1}});
    let waiting = exists_command();
    let waits_behind_the_insert = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let sooner = Instant::now() + Duration::from_millis(600);
        store.execute_within(&waiting, Some(sooner)).await
    };
    let (inserted, waited) = tokio::join!(store.execute(&insert), waits_behind_the_insert);
    for answer in [inserted, waited] {
        let failure = answer.expect_err("a stalled byckr passes the deadline");
        let diagnostic = &failure.diagnostics()[0];
        assert_eq!(diagnostic.code.to_string(), "KY2160");
        assert_eq!(
            diagnostic.message,
            "Managed storage operation deadline exceeded during BYCKR putData; the store-time budget is spent and writes may have committed. KYCKR stops that BYCKR process, and the next call waits until it has exited."
        );
    }
    let started = Instant::now();
    let answer = store.execute(&exists_command()).await;
    assert_eq!(
        answer.expect("the grace and the kill count as start-up time, not against the 1 s timeout"),
        json!(true)
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    for _ in 0..3 {
        let answer = store.execute(&exists_command()).await;
        assert_eq!(answer.expect("no EROOTLOCKED after the stall"), json!(true));
    }
    assert!(!signal(&stalled, "-0"), "the stalled byckr has exited");
    assert_ne!(fylo_process_id(&root), stalled);
}
