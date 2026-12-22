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
    const RECORDS: &'static str = "data/jobs/records";
    const INPUT: &'static str = "{\"name\":\"a\"}";
    const GO_MIRROR: &'static str = "type Mirror struct {\n\tName string `json:\"name\"`\n}\n";
    const GO_MIRROR_WITH_SIZE: &'static str =
        "type Mirror struct {\n\tName string `json:\"name\"`\n\tSize int64  `json:\"size\"`\n}\n";
    const GO_QUICK: &'static str = "// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) (Mirror, error) {\n\treturn mirror, nil\n}\n";
    const GO_SLOW: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) Mirror {\n\ttime.Sleep(60 * time.Second)\n\treturn mirror\n}\n";
    const GO_SHORT_DEADLINE: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":1,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) Mirror {\n\ttime.Sleep(60 * time.Second)\n\treturn mirror\n}\n";
    const RUNS_CONTROLLER: &'static str = "@RequestRoute(\"/runs\")\n@Allow(Admin)\nexport class RunsController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getList(@FromJobs(\"quick\") jobs) {\n    return jobs\n  }\n}\n";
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
    let started = std::time::Instant::now();
    stop.send(()).expect("stop");
    tokio::time::timeout(JobProject::SHUTDOWN_DEADLINE, running)
        .await
        .expect("server ended in time")
        .expect("join")
        .expect("served");
    assert!(started.elapsed() < JobProject::SHUTDOWN_DEADLINE);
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
