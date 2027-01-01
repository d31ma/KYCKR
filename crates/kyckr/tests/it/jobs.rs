#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::{BackendBinding, BackendLife, DevServer, ServerHost, ServerKind};
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_source::application::ServerOverrides;

struct JobProject;

impl JobProject {
    const FREE_PORT: u16 = 0;
    const ADMIN_KEY: &'static str = "admin";
    const READER_KEY: &'static str = "reader";
    const ANSWER_DEADLINE: Duration = Duration::from_mins(2);
    const STATE_DEADLINE: Duration = Duration::from_mins(1);
    const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(11);
    const STEP: Duration = Duration::from_millis(100);
    const RECORDS: &'static str = "data/jobs/records";
    const INPUT: &'static str = "{\"name\":\"a\"}";
    const RUNS_CONTROLLER: &'static str = "@RequestRoute(\"/runs\")\n@Allow(Admin)\nexport class RunsController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getList(@FromJobs(\"quick\") jobs) {\n    return jobs\n  }\n}\n";
    const GO_MIRROR: &'static str = "type Mirror struct {\n\tName string `json:\"name\"`\n}\n";
    const GO_MIRROR_WITH_SIZE: &'static str =
        "type Mirror struct {\n\tName string `json:\"name\"`\n\tSize int64  `json:\"size\"`\n}\n";
    const GO_QUICK: &'static str = "// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) (Mirror, error) {\n\treturn mirror, nil\n}\n";
    const GO_SLOW: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) Mirror {\n\ttime.Sleep(60 * time.Second)\n\treturn mirror\n}\n";
    const GO_SHORT_DEADLINE: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":1,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) Mirror {\n\ttime.Sleep(60 * time.Second)\n\treturn mirror\n}\n";
    const FILES: [(&'static str, &'static str); 7] = [
        ("server/roles/Admin.js", "export default class Admin {}\n"),
        ("server/roles/Reader.js", "export default class Reader {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key === 'admin') {\n      return { user: 'ops-admin', roles: ['Admin'] }\n    }\n    if (key === 'reader') {\n      return { user: 'plain-reader', roles: ['Reader'] }\n    }\n    return null\n  }\n}\n",
        ),
        (
            "server/models/Mirror.ts",
            "export interface Mirror {\n  name: string;\n}\n",
        ),
        (
            "server/controllers/JobsController.ts",
            "@RequestRoute(\"/jobs\")\n@Allow(Admin)\nexport class JobsController {\n  @PostRoute(\"/quick\")\n  @StartsJob(\"quick\")\n  postQuick(@FromBody input: Mirror): Mirror {\n    return input\n  }\n\n  @PostRoute(\"/slow\")\n  @StartsJob(\"slow\")\n  postSlow(@FromBody input: Mirror): Mirror {\n    return input\n  }\n\n  @PostRoute(\"/stop\")\n  @StopsJob(\"slow\")\n  postStop(@FromBody id: string): string {\n    return id\n  }\n}\n",
        ),
        (
            "server/workers/quick.ts",
            "@Job({\"mostseconds\":60})\nexport class Handler {\n  static POST(mirror: Mirror) {\n    return { ok: mirror.name }\n  }\n}\n",
        ),
        (
            "server/workers/slow.ts",
            "@Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":1})\nexport class Handler {\n  static async POST(mirror: Mirror) {\n    await new Promise((done) => setTimeout(done, 60000))\n    return { ok: mirror.name }\n  }\n}\n",
        ),
    ];

    fn create(server: &Value) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, source) in Self::FILES {
            Self::write(&root.path().join(relative), source);
        }
        let application = serde_json::json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "server": server
        });
        Self::write(
            &root.path().join("server/application.json"),
            &application.to_string(),
        );
        root
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    async fn bind(root: &Path) -> Result<DevServer, kyckr::Failure> {
        let project = BackendServer::discover(root)?;
        let overrides = ServerOverrides {
            profiles: Vec::new(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(Self::FREE_PORT),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application,
            secret: String::from(BackendServer::SECRET),
            port: Self::FREE_PORT,
            life: Arc::new(BackendLife::new()),
            floors: kyckr::OperatorFloors::default(),
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    async fn run(
        root: &Path,
    ) -> (
        u16,
        tokio::sync::oneshot::Sender<()>,
        tokio::task::JoinHandle<Result<(), kyckr::Failure>>,
    ) {
        let server = Self::bind(root).await.expect("bind");
        let port = server.address().port();
        let (stop, wait) = tokio::sync::oneshot::channel::<()>();
        let running = tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        (port, stop, running)
    }

    async fn post(port: u16, path: &str, key: &str, body: &str) -> String {
        let raw = format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        Self::exchange(port, &BackendServer::with_secret(&raw)).await
    }

    async fn get(port: u16, path: &str, key: &str) -> String {
        let raw = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {key}\r\nConnection: close\r\n\r\n"
        );
        Self::exchange(port, &BackendServer::with_secret(&raw)).await
    }

    async fn get_without_secret(port: u16, path: &str) -> String {
        let raw = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        Self::exchange(port, &raw).await
    }

    async fn exchange(port: u16, raw: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        stream.write_all(raw.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Self::ANSWER_DEADLINE, stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        String::from_utf8_lossy(&answer).into_owned()
    }

    fn started_id(answer: &str) -> String {
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with("HTTP/1.1 202"), "{answer}");
        let value: Value = serde_json::from_str(body).expect("json answer");
        value["id"].as_str().expect("job id").to_owned()
    }

    fn state(root: &Path, id: &str) -> Option<String> {
        let path = root.join(Self::RECORDS).join(format!("{id}.json"));
        let text = std::fs::read_to_string(path).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        value["state"].as_str().map(str::to_owned)
    }

    async fn wait_for_state(root: &Path, id: &str, wanted: &str, deadline: Duration) {
        let end = tokio::time::Instant::now() + deadline;
        while tokio::time::Instant::now() < end {
            if Self::state(root, id).as_deref() == Some(wanted) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!(
            "job {id} did not reach {wanted}: {:?}",
            Self::state(root, id)
        );
    }

    async fn ends_within<Ended>(
        running: &tokio::task::JoinHandle<Ended>,
        deadline: Duration,
    ) -> bool {
        let mut steps_left = deadline.as_millis() / Self::STEP.as_millis();
        while steps_left > 0 && !running.is_finished() {
            tokio::time::sleep(Self::STEP).await;
            steps_left -= 1;
        }
        running.is_finished()
    }

    fn record_count(root: &Path) -> usize {
        std::fs::read_dir(root.join(Self::RECORDS)).map_or(0, Iterator::count)
    }

    fn use_go_worker(root: &Path, job: &str, model: &str, worker: &str) {
        std::fs::remove_file(root.join(format!("server/workers/{job}.ts"))).expect("worker");
        Self::write(&root.join("server/models/Mirror.go"), model);
        Self::write(&root.join(format!("server/workers/{job}.go")), worker);
    }

    fn write_controller(root: &Path, source: &str) {
        Self::write(&root.join("server/controllers/JobsController.ts"), source);
    }
}

#[tokio::test]
async fn a_role_holder_starts_a_job_gets_202_with_an_id_and_the_job_finishes() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let answer = JobProject::post(
        port,
        "/jobs/quick",
        JobProject::ADMIN_KEY,
        JobProject::INPUT,
    )
    .await;
    let id = JobProject::started_id(&answer);
    JobProject::wait_for_state(root.path(), &id, "done", JobProject::STATE_DEADLINE).await;
}

#[tokio::test]
async fn a_caller_without_the_role_gets_403_and_no_job_is_recorded() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let answer = JobProject::post(
        port,
        "/jobs/quick",
        JobProject::READER_KEY,
        JobProject::INPUT,
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    let answer = JobProject::post(port, "/jobs/quick", "unknown", JobProject::INPUT).await;
    assert!(!answer.starts_with("HTTP/1.1 2"), "{answer}");
    assert_eq!(JobProject::record_count(root.path()), 0);
}

#[tokio::test]
async fn too_many_waiting_jobs_answer_503_with_retry_after() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let running = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    JobProject::wait_for_state(root.path(), &running, "running", JobProject::STATE_DEADLINE).await;
    let waiting = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    assert_eq!(
        JobProject::state(root.path(), &waiting).as_deref(),
        Some("waiting")
    );
    let refused =
        JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await;
    assert!(refused.starts_with("HTTP/1.1 503"), "{refused}");
    assert!(
        refused.to_ascii_lowercase().contains("retry-after:"),
        "{refused}"
    );
    assert!(refused.contains("KY2234"), "{refused}");
    assert_eq!(JobProject::record_count(root.path()), 2);
}

#[tokio::test]
async fn parallel_starts_never_pass_the_waiting_limit() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let calls: Vec<_> = (0..8)
        .map(|_| {
            tokio::spawn(JobProject::post(
                port,
                "/jobs/slow",
                JobProject::ADMIN_KEY,
                JobProject::INPUT,
            ))
        })
        .collect();
    let mut accepted = 0;
    for call in calls {
        let answer = call.await.expect("call");
        accepted += usize::from(answer.starts_with("HTTP/1.1 202"));
    }
    assert!(accepted <= 2, "{accepted} jobs accepted");
    assert_eq!(JobProject::record_count(root.path()), accepted);
}

#[tokio::test]
async fn a_stop_route_stops_a_running_job_of_its_own_job_only() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let quick = JobProject::started_id(
        &JobProject::post(
            port,
            "/jobs/quick",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    let other = JobProject::post(
        port,
        "/jobs/stop",
        JobProject::ADMIN_KEY,
        &format!("\"{quick}\""),
    )
    .await;
    assert!(other.starts_with("HTTP/1.1 404"), "{other}");
    let slow = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    JobProject::wait_for_state(root.path(), &slow, "running", JobProject::STATE_DEADLINE).await;
    let stopped = JobProject::post(
        port,
        "/jobs/stop",
        JobProject::ADMIN_KEY,
        &format!("\"{slow}\""),
    )
    .await;
    assert!(stopped.starts_with("HTTP/1.1 200"), "{stopped}");
    JobProject::wait_for_state(root.path(), &slow, "stopped", JobProject::SHUTDOWN_DEADLINE).await;
    let reader = JobProject::post(
        port,
        "/jobs/stop",
        JobProject::READER_KEY,
        &format!("\"{slow}\""),
    )
    .await;
    assert!(reader.starts_with("HTTP/1.1 403"), "{reader}");
}

#[tokio::test]
async fn shutdown_marks_a_running_job_interrupted_within_the_launcher_time() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, stop, running) = JobProject::run(root.path()).await;
    let slow = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    JobProject::wait_for_state(root.path(), &slow, "running", JobProject::STATE_DEADLINE).await;
    stop.send(()).expect("stop");
    assert!(
        JobProject::ends_within(&running, JobProject::SHUTDOWN_DEADLINE).await,
        "the server still runs"
    );
    running.await.expect("join").expect("served");
    assert_eq!(
        JobProject::state(root.path(), &slow).as_deref(),
        Some("interrupted")
    );
}

#[tokio::test]
async fn workers_off_also_stops_jobs_and_records_nothing() {
    let root = JobProject::create(&serde_json::json!({ "workers": false }));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let answer = JobProject::post(
        port,
        "/jobs/quick",
        JobProject::ADMIN_KEY,
        JobProject::INPUT,
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 503"), "{answer}");
    assert_eq!(JobProject::record_count(root.path()), 0);
}

#[tokio::test]
async fn a_start_route_for_an_unknown_job_does_not_start() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write_controller(
        root.path(),
        "@RequestRoute(\"/jobs\")\n@Allow(Admin)\nexport class JobsController {\n  @PostRoute\n  @StartsJob(\"missing\")\n  postStart(@FromBody input: Mirror): Mirror {\n    return input\n  }\n}\n",
    );
    let text = JobProject::bind(root.path())
        .await
        .expect_err("refused")
        .to_string();
    assert!(text.contains("1504") || text.contains("KY2230"), "{text}");
    assert!(text.contains("missing"), "{text}");
}

#[tokio::test]
async fn a_job_route_without_a_role_does_not_start() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write_controller(
        root.path(),
        "@RequestRoute(\"/jobs\")\n@Public\nexport class JobsController {\n  @PostRoute\n  @StopsJob(\"slow\")\n  postStop(@FromBody id) {\n    return id\n  }\n}\n",
    );
    let text = JobProject::bind(root.path())
        .await
        .expect_err("refused")
        .to_string();
    assert!(text.contains("KY2230"), "{text}");
    assert!(text.contains("@StopsJob"), "{text}");
}

#[tokio::test]
async fn a_from_jobs_route_lists_the_jobs_of_its_job_without_their_input() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write(
        &root.path().join("server/controllers/RunsController.js"),
        JobProject::RUNS_CONTROLLER,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/jobs/quick",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    JobProject::wait_for_state(root.path(), &id, "done", JobProject::STATE_DEADLINE).await;
    let answer = JobProject::get(port, "/runs", JobProject::ADMIN_KEY).await;
    let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
    assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
    let list: Value = serde_json::from_str(body).expect("json list");
    let first = &list.as_array().expect("array")[0];
    assert_eq!(first["id"], Value::from(id));
    assert_eq!(first["state"], Value::from("done"));
    assert!(first["started"].is_u64(), "{body}");
    assert!(first["ended"].is_u64(), "{body}");
    assert!(first.get("input").is_none(), "{body}");
    assert!(!body.contains("\"name\""), "{body}");
}

#[tokio::test]
async fn a_from_jobs_route_refuses_a_caller_without_the_role() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write(
        &root.path().join("server/controllers/RunsController.js"),
        JobProject::RUNS_CONTROLLER,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let answer = JobProject::get(port, "/runs", JobProject::READER_KEY).await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}

#[tokio::test]
async fn a_from_jobs_route_without_a_role_does_not_start() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write(
        &root.path().join("server/controllers/RunsController.js"),
        "@RequestRoute(\"/runs\")\n@Public\nexport class RunsController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getList(@FromJobs(\"slow\") jobs) {\n    return jobs\n  }\n}\n",
    );
    let text = JobProject::bind(root.path())
        .await
        .expect_err("refused")
        .to_string();
    assert!(text.contains("KY2230"), "{text}");
    assert!(text.contains("@FromJobs"), "{text}");
}

#[tokio::test]
async fn a_from_jobs_route_for_an_unknown_job_does_not_start() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write(
        &root.path().join("server/controllers/RunsController.js"),
        &JobProject::RUNS_CONTROLLER.replace("\"quick\"", "\"missing\""),
    );
    let text = JobProject::bind(root.path())
        .await
        .expect_err("refused")
        .to_string();
    assert!(text.contains("missing"), "{text}");
}

#[tokio::test]
async fn the_operator_job_list_without_the_backend_secret_answers_403() {
    let root = JobProject::create(&serde_json::json!({}));
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let answer = JobProject::get_without_secret(port, "/.yckr/jobs").await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    let answer = JobProject::get(port, "/.yckr/jobs", JobProject::ADMIN_KEY).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
}

struct ProgressProject;

impl ProgressProject {
    const CONTROLLER: &'static str = "@RequestRoute(\"/counted\")\n@Allow(Admin)\nexport class CountedController {\n  @PostRoute(\"/start\")\n  @StartsJob(\"counted\")\n  postCounted(@FromBody input: Mirror): Mirror {\n    return input\n  }\n}\n";
    const LIST_CONTROLLER: &'static str = "@RequestRoute(\"/counted\")\n@Allow(Admin)\nexport class CountedRunsController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getCounted(@FromJobs(\"counted\") runs) {\n    return runs\n  }\n}\n";
    const WORKER: &'static str = r#"import { renameSync, writeFileSync } from 'node:fs'

@Job({"mostseconds":240})
export class Handler {
  static readonly STEPS = STEPS_VALUE
  static readonly TOTAL = TOTAL_VALUE
  static readonly PAUSE = PAUSE_VALUE
  static readonly FAILS = FAILS_VALUE

  static async POST(mirror: Mirror) {
    for (let step = 1; step <= Handler.STEPS; step++) {
      Handler.report(step)
      if (Handler.PAUSE > 0) {
        await new Promise((done) => setTimeout(done, Handler.PAUSE))
      }
    }
    if (Handler.FAILS) {
      throw new Error('the copy broke')
    }
    return { ok: mirror.name }
  }

  static report(step: number): void {
    const path = process.env.KYCKR_JOB_PROGRESS ?? ''
    const next = path + '.next'
    writeFileSync(next, JSON.stringify({ done: step, total: Handler.TOTAL, unit: 'files', text: 'copying' }))
    renameSync(next, path)
  }
}
"#;

    fn create(steps: u32, total: u32, pause: u32, fails: bool) -> tempfile::TempDir {
        let root = JobProject::create(&serde_json::json!({}));
        let worker = Self::WORKER
            .replace("STEPS_VALUE", &steps.to_string())
            .replace("TOTAL_VALUE", &total.to_string())
            .replace("PAUSE_VALUE", &pause.to_string())
            .replace("FAILS_VALUE", &fails.to_string());
        JobProject::write(&root.path().join("server/workers/counted.ts"), &worker);
        JobProject::write(
            &root.path().join("server/controllers/CountedController.ts"),
            Self::CONTROLLER,
        );
        JobProject::write(
            &root
                .path()
                .join("server/controllers/CountedRunsController.js"),
            Self::LIST_CONTROLLER,
        );
        root
    }

    async fn listed(port: u16, path: &str) -> Value {
        let answer = JobProject::get(port, path, JobProject::ADMIN_KEY).await;
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
        serde_json::from_str(body).expect("json list")
    }

    async fn progress_of(port: u16, path: &str, id: &str) -> Value {
        let list = Self::listed(port, path).await;
        list.as_array()
            .expect("array")
            .iter()
            .find(|entry| entry["id"] == id)
            .map_or(Value::Null, |entry| {
                entry.get("progress").cloned().unwrap_or(Value::Null)
            })
    }

    fn saved_record(root: &Path, id: &str) -> Value {
        let path = root.join(JobProject::RECORDS).join(format!("{id}.json"));
        let text = std::fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }

    async fn seen_while_running(root: &Path, port: u16, id: &str) -> Vec<u64> {
        let mut seen = Vec::new();
        loop {
            let saved = Self::saved_record(root, id);
            let progress = Self::progress_of(port, "/counted", id).await;
            if saved["state"] == "done" {
                return seen;
            }
            assert!(saved.get("progress").is_none(), "{saved}");
            seen.extend(progress["done"].as_u64());
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }
}

#[tokio::test]
async fn a_job_reports_progress_and_the_lists_show_it_rising_and_final() {
    let root = ProgressProject::create(5, 5, 600, false);
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/counted/start",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    let seen = ProgressProject::seen_while_running(root.path(), port, &id).await;
    let mut distinct = seen.clone();
    distinct.dedup();
    assert!(distinct.len() >= 2, "{seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "{seen:?}");
    let route = ProgressProject::progress_of(port, "/counted", &id).await;
    assert_eq!(
        route,
        serde_json::json!({"done": 5, "total": 5, "unit": "files", "text": "copying"})
    );
    let operator = ProgressProject::progress_of(port, "/.yckr/jobs", &id).await;
    assert_eq!(operator, route);
    assert_eq!(
        ProgressProject::saved_record(root.path(), &id)["progress"],
        route
    );
}

#[tokio::test]
async fn a_failed_job_keeps_its_last_progress() {
    let root = ProgressProject::create(3, 10, 400, true);
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/counted/start",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    JobProject::wait_for_state(root.path(), &id, "failed", JobProject::STATE_DEADLINE).await;
    let progress = ProgressProject::progress_of(port, "/counted", &id).await;
    assert_eq!(progress["done"], 3, "{progress}");
    assert_eq!(progress["total"], 10, "{progress}");
}

#[tokio::test]
async fn a_job_that_never_reports_has_no_progress_field() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::write(
        &root.path().join("server/controllers/RunsController.js"),
        JobProject::RUNS_CONTROLLER,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/jobs/quick",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    JobProject::wait_for_state(root.path(), &id, "done", JobProject::STATE_DEADLINE).await;
    for path in ["/runs", "/.yckr/jobs"] {
        let list = ProgressProject::listed(port, path).await;
        let entry = &list.as_array().expect("array")[0];
        assert!(entry.get("progress").is_none(), "{list}");
    }
}

#[tokio::test]
async fn a_tight_loop_of_10000_reports_writes_the_record_once_at_the_end() {
    let root = ProgressProject::create(10_000, 10_000, 0, false);
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/counted/start",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    let _seen = ProgressProject::seen_while_running(root.path(), port, &id).await;
    let saved = ProgressProject::saved_record(root.path(), &id);
    assert_eq!(saved["progress"]["done"], 10_000, "{saved}");
}

#[tokio::test]
async fn a_go_worker_whose_model_no_longer_fits_the_stored_input_fails_the_job() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::use_go_worker(
        root.path(),
        "quick",
        JobProject::GO_MIRROR_WITH_SIZE,
        JobProject::GO_QUICK,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let id = JobProject::started_id(
        &JobProject::post(
            port,
            "/jobs/quick",
            JobProject::ADMIN_KEY,
            JobProject::INPUT,
        )
        .await,
    );
    JobProject::wait_for_state(root.path(), &id, "failed", JobProject::STATE_DEADLINE).await;
    assert_eq!(
        ProgressProject::saved_record(root.path(), &id)["error"],
        "The job input does not fit: 'body.size' is required."
    );
}

#[tokio::test]
async fn a_stop_route_stops_a_running_go_worker_that_takes_a_model() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::use_go_worker(
        root.path(),
        "slow",
        JobProject::GO_MIRROR,
        JobProject::GO_SLOW,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let slow = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    JobProject::wait_for_state(root.path(), &slow, "running", JobProject::STATE_DEADLINE).await;
    let stopped = JobProject::post(
        port,
        "/jobs/stop",
        JobProject::ADMIN_KEY,
        &format!("\"{slow}\""),
    )
    .await;
    assert!(stopped.starts_with("HTTP/1.1 200"), "{stopped}");
    JobProject::wait_for_state(root.path(), &slow, "stopped", JobProject::SHUTDOWN_DEADLINE).await;
}

#[tokio::test]
async fn a_go_worker_that_takes_a_model_fails_at_its_deadline() {
    let root = JobProject::create(&serde_json::json!({}));
    JobProject::use_go_worker(
        root.path(),
        "slow",
        JobProject::GO_MIRROR,
        JobProject::GO_SHORT_DEADLINE,
    );
    let (port, _stop, _running) = JobProject::run(root.path()).await;
    let slow = JobProject::started_id(
        &JobProject::post(port, "/jobs/slow", JobProject::ADMIN_KEY, JobProject::INPUT).await,
    );
    JobProject::wait_for_state(root.path(), &slow, "failed", JobProject::STATE_DEADLINE).await;
}

struct StoredInput;

impl StoredInput {
    const ID: &'static str = "a1-b2-c3";
    const MODEL: &'static str =
        "export interface Mirror {\n  name: string;\n  size: number;\n  note?: string;\n}\n";
    const CONTROLLER: &'static str = "@RequestRoute(\"/jobs\")\n@Allow(Admin)\nexport class JobsController {\n  @PostRoute(\"/stop\")\n  @StopsJob(\"quick\")\n  postStop(@FromBody id: string): string {\n    return id\n  }\n}\n";
    const WORKER: &'static str = "import { writeFileSync } from 'node:fs'\n\n@Job({\"mostseconds\":60})\nexport class Handler {\n  static POST(mirror: Mirror) {\n    writeFileSync(MARK_PATH, 'ran')\n    return { ok: true }\n  }\n}\n";

    fn create(input: &Value) -> tempfile::TempDir {
        let root = JobProject::create(&serde_json::json!({}));
        let mark = Value::from(Self::mark(root.path()).to_string_lossy());
        let worker = Self::WORKER.replace("MARK_PATH", &mark.to_string());
        std::fs::remove_file(root.path().join("server/workers/slow.ts")).expect("worker");
        JobProject::write_controller(root.path(), Self::CONTROLLER);
        JobProject::write(&root.path().join("server/models/Mirror.ts"), Self::MODEL);
        JobProject::write(&root.path().join("server/workers/quick.ts"), &worker);
        JobProject::write(
            &root
                .path()
                .join(JobProject::RECORDS)
                .join(format!("{}.json", Self::ID)),
            &Self::record(input).to_string(),
        );
        root
    }

    fn mark(root: &Path) -> std::path::PathBuf {
        root.join("ran.txt")
    }

    fn record(input: &Value) -> Value {
        serde_json::json!({
            "id": Self::ID,
            "job": "quick",
            "state": "waiting",
            "restart": true,
            "created": 1,
            "input": input
        })
    }

    async fn ends(input: &Value, state: &str) -> (Value, bool) {
        let root = Self::create(input);
        let (_port, _stop, _running) = JobProject::run(root.path()).await;
        JobProject::wait_for_state(root.path(), Self::ID, state, JobProject::STATE_DEADLINE).await;
        let record = ProgressProject::saved_record(root.path(), Self::ID);
        (record["error"].clone(), Self::mark(root.path()).exists())
    }

    async fn is_refused(input: &Value, error: &str) {
        let (saved, ran) = Self::ends(input, "failed").await;
        assert_eq!(saved, Value::from(error));
        assert!(!ran, "the worker ran");
    }
}

#[tokio::test]
async fn a_stored_input_that_fits_its_model_runs_the_worker() {
    let input = serde_json::json!({ "name": "photos", "size": 3 });
    assert_eq!(StoredInput::ends(&input, "done").await, (Value::Null, true));
}

#[tokio::test]
async fn a_stored_input_with_a_missing_field_fails_before_the_worker_runs() {
    StoredInput::is_refused(
        &serde_json::json!({ "name": "photos" }),
        "The job input does not fit: 'body.size' is required.",
    )
    .await;
}

#[tokio::test]
async fn a_stored_input_with_an_unknown_field_fails_before_the_worker_runs() {
    StoredInput::is_refused(
        &serde_json::json!({ "name": "photos", "size": 3, "color": "red" }),
        "The job input does not fit: 'body' contains a field not declared in Mirror.",
    )
    .await;
}

#[tokio::test]
async fn a_stored_input_with_a_wrong_type_fails_before_the_worker_runs() {
    StoredInput::is_refused(
        &serde_json::json!({ "name": "photos", "size": "large" }),
        "The job input does not fit: 'body.size' must be a number.",
    )
    .await;
}
