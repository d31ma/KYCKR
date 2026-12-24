#![allow(clippy::expect_used)]

use super::job_progress_languages::JobProgressLanguages;
use super::{HandlerSupervisor, HandlerSupervisorOptions, JobOutcome, JobProcess};
use crate::handler::{HandlerCancellation, YonIsolationPolicy};
use std::fs;
use std::time::Duration;
use tokio::time::Instant;

struct JobProcessTests;

impl JobProcessTests {
    const SLOW_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    await new Promise((resolve) => setTimeout(resolve, 2500))
    return { done: true }
  }
}
";

    const ENDLESS_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    await new Promise((resolve) => setTimeout(resolve, 60000))
    return { done: true }
  }
}
";

    #[cfg(unix)]
    const STUBBORN_JAVASCRIPT: &'static str = r"
import { spawn } from 'node:child_process'
import { writeFileSync } from 'node:fs'
export class Handler {
  static async POST(request) {
    process.on('SIGTERM', () => {})
    process.on('SIGINT', () => {})
    const child = spawn('sleep', ['60'], { stdio: 'ignore' })
    writeFileSync(await request.text(), String(child.pid))
    await new Promise((resolve) => setTimeout(resolve, 60000))
    return { done: true }
  }
}
";

    const INPUT_JAVASCRIPT: &'static str = r"
export class Handler {
  static async POST(request) {
    let ended = false
    process.stdin.on('end', () => { ended = true })
    await new Promise((resolve) => setTimeout(resolve, 1500))
    return { ended }
  }
}
";

    const SLOW_GO: &'static str = r#"package main

import (
	"io"
	"net/http"
	"strings"
	"time"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	time.Sleep(2500 * time.Millisecond)
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(`{"done":true}`))}
}
"#;

    const STOP_READING_GO: &'static str = r#"package main

import (
	"io"
	"net/http"
	"os"
	"strconv"
	"strings"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	progress := JobProgress{}
	input, failure := io.ReadAll(os.Stdin)
	ended := failure == nil && len(input) == 0
	open := progress.Context().Err() == nil && !progress.Stopped()
	answer := `{"open":` + strconv.FormatBool(open) + `,"ended":` + strconv.FormatBool(ended) + `}`
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(answer))}
}
"#;

    #[cfg(unix)]
    fn process_exists(pid: &str) -> bool {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[tokio::test]
async fn a_javascript_job_process_runs_longer_than_the_handler_deadline() {
    if !JobProgressLanguages::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "js", JobProcessTests::SLOW_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(20), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await;
    assert_eq!(JobProgressLanguages::finished_body(&outcome)["done"], true);
}

#[tokio::test]
async fn a_go_job_process_runs_longer_than_the_handler_deadline() {
    if !JobProgressLanguages::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "go", JobProcessTests::SLOW_GO);
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await;
    assert_eq!(JobProgressLanguages::finished_body(&outcome)["done"], true);
}

#[tokio::test]
async fn a_job_process_ends_at_its_own_longest_time() {
    if !JobProgressLanguages::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "js", JobProcessTests::ENDLESS_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(3), HandlerCancellation::default());
    let started = Instant::now();
    let outcome = job
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await;
    assert!(matches!(outcome, JobOutcome::TimedOut), "{outcome:?}");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "{:?}",
        started.elapsed()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_stopped_job_process_ends_within_the_stop_grace_with_its_children() {
    if !JobProgressLanguages::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let pid_file = root.path().join("child.pid");
    let source = JobProgressLanguages::source(&root, "js", JobProcessTests::STUBBORN_JAVASCRIPT);
    let stop = HandlerCancellation::default();
    let job = JobProcess::new(Duration::from_mins(2), stop.clone());
    let stopper = stop.clone();
    let watched = pid_file.clone();
    tokio::spawn(async move {
        while !watched.exists() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        stopper.cancel();
    });
    let supervisor = JobProgressLanguages::supervisor(16);
    let request = JobProgressLanguages::request(&pid_file.to_string_lossy());
    let started = Instant::now();
    let outcome = job.run(&supervisor, &source, &request).await;
    let waited = started.elapsed();
    assert!(matches!(outcome, JobOutcome::Stopped), "{outcome:?}");
    assert!(waited < Duration::from_secs(15), "{waited:?}");
    let child = fs::read_to_string(&pid_file).expect("child pid");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !JobProcessTests::process_exists(&child),
        "child {child} still runs"
    );
}

#[tokio::test]
async fn a_running_job_process_takes_no_request_place() {
    if !JobProgressLanguages::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let endless = JobProgressLanguages::source(&root, "js", JobProcessTests::ENDLESS_JAVASCRIPT);
    let supervisor = JobProgressLanguages::supervisor(1);
    let stop = HandlerCancellation::default();
    let job = JobProcess::new(Duration::from_mins(1), stop.clone());
    let job_supervisor = supervisor.clone();
    let running = tokio::spawn(async move {
        job.run(
            &job_supervisor,
            &endless,
            &JobProgressLanguages::request(""),
        )
        .await
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let quick_root = tempfile::tempdir().expect("project");
    let quick = JobProgressLanguages::source(
        &quick_root,
        "js",
        "export class Handler { static POST() { return { quick: true } } }",
    );
    let answered = tokio::time::timeout(
        Duration::from_secs(20),
        supervisor.invoke(
            &quick,
            &JobProgressLanguages::request(""),
            &HandlerCancellation::default(),
        ),
    )
    .await
    .expect("the request does not wait for the job")
    .expect("the request is answered");
    assert_eq!(answered.status, 200);
    stop.cancel();
    let outcome = running.await.expect("job task");
    assert!(matches!(outcome, JobOutcome::Stopped), "{outcome:?}");
}

#[tokio::test]
async fn a_job_process_keeps_its_input_open_until_it_ends() {
    if !JobProgressLanguages::usable("node", "--version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "js", JobProcessTests::INPUT_JAVASCRIPT);
    let job = JobProcess::new(Duration::from_secs(20), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await;
    assert_eq!(
        JobProgressLanguages::finished_body(&outcome)["ended"],
        false
    );
}

#[tokio::test]
async fn a_go_job_that_is_not_stopped_has_an_open_context_and_an_empty_input() {
    if !JobProgressLanguages::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "go", JobProcessTests::STOP_READING_GO);
    let job = JobProcess::new(Duration::from_mins(2), HandlerCancellation::default());
    let outcome = job
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request("{}"),
        )
        .await;
    assert_eq!(
        JobProgressLanguages::finished_body(&outcome),
        serde_json::json!({"open": true, "ended": true})
    );
}

#[tokio::test]
async fn a_go_handler_outside_a_job_has_a_context_that_is_not_stopped() {
    if !JobProgressLanguages::usable("go", "version") {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = JobProgressLanguages::source(&root, "go", JobProcessTests::STOP_READING_GO);
    let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
        isolation: YonIsolationPolicy::Process,
        default_timeout: Duration::from_mins(1),
        ..HandlerSupervisorOptions::default()
    })
    .expect("valid supervisor");
    let answer = supervisor
        .invoke(
            &source,
            &JobProgressLanguages::request("{}"),
            &HandlerCancellation::default(),
        )
        .await
        .expect("the request is answered");
    let outcome = JobOutcome::Finished(answer);
    assert_eq!(JobProgressLanguages::finished_body(&outcome)["open"], true);
}
