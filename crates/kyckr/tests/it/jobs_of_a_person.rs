#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use kyckr::{BackendBinding, BackendLife, DevServer, ServerHost, ServerKind};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_source::application::ServerOverrides;

pub(crate) struct PersonalJobs {
    pub(crate) root: tempfile::TempDir,
    port: u16,
    pub(crate) running: tokio::sync::oneshot::Sender<()>,
}

impl PersonalJobs {
    const DEADLINE: Duration = Duration::from_mins(2);
    const IDENTITY: &'static str = "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    if (key === 'unnamed') {\n      return { name: 'Ada', roles: [] }\n    }\n    if (key === 'numbered') {\n      return { id: 7, roles: [] }\n    }\n    return { user: key, roles: key === 'boss' ? ['Admin'] : [] }\n  }\n}\n";
    const CONTROLLER: &'static str = "@RequestRoute(\"/copies\")\n@SignedIn\nexport class CopiesController {\n  @PostRoute\n  @StartsJob(\"copy\")\n  postCopy(@FromBody input: Copy): Copy {\n    return input\n  }\n\n  @PostRoute(\"/stop\")\n  @StopsJob(\"copy\")\n  postStop(@FromBody id: string): string {\n    return id\n  }\n\n  @PostRoute(\"/clear\")\n  @ClearsJobs(\"copy\")\n  postClear(): string {\n    return \"\"\n  }\n}\n";
    const LIST_CONTROLLER: &'static str = "@RequestRoute(\"/copies\")\n@SignedIn\nexport class CopyListController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getCopies(@FromJobs(\"copy\") copies) {\n    return copies\n  }\n}\n";
    const MODEL: &'static str = "export interface Copy {\n  title: string;\n  secret: string;\n}\n";
    const GO_MODEL: &'static str = "type Copy struct {\n\tTitle  string `json:\"title\"`\n\tSecret string `json:\"secret\"`\n}\n";
    const SLOW: &'static str = "@Job({\"mostseconds\":120,\"mostatonce\":4})\nexport class Handler {\n  static async POST(copy: Copy) {\n    await new Promise((done) => setTimeout(done, 60000))\n    return { ok: copy.title }\n  }\n}\n";
    const THROWS: &'static str = "@Job({\"mostseconds\":60})\nexport class Handler {\n  static async POST(copy: Copy) {\n    throw new Error('the disk is full')\n  }\n}\n";
    const GO_FAILS: &'static str = "import \"errors\"\n\n// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(copied Copy) (Copy, error) {\n\treturn copied, errors.New(\"the disk is full: \" + JobProgress{}.JobId())\n}\n";
    const INPUT: &'static str = "{\"title\":\"Copy 3 items\",\"secret\":\"input-secret\"}";

    pub(crate) async fn serve(worker: (&str, &str), jobs: &Value) -> Self {
        Self::serve_files(&[worker], jobs).await
    }

    pub(crate) async fn serve_files(more: &[(&str, &str)], jobs: &Value) -> Self {
        let root = tempfile::tempdir().expect("project");
        let application = json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "handlers": { "jobs": jobs }
        });
        let files = [
            ("server/roles/Admin.js", "export default class Admin {}\n"),
            ("server/controllers/AppIdentityProvider.js", Self::IDENTITY),
            ("server/controllers/CopiesController.ts", Self::CONTROLLER),
            (
                "server/controllers/CopyListController.js",
                Self::LIST_CONTROLLER,
            ),
            ("server/models/Copy.ts", Self::MODEL),
            ("server/models/Copy.go", Self::GO_MODEL),
            ("server/application.json", &application.to_string()),
        ];
        for (relative, text) in files.iter().chain(more) {
            Self::write(&root.path().join(relative), text);
        }
        let server = Self::bind(root.path()).await.expect("bind");
        let port = server.address().port();
        let (stop, wait) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        Self {
            root,
            port,
            running: stop,
        }
    }

    async fn slow() -> Self {
        let jobs = json!({ "adminrole": "Admin", "titlefield": "title" });
        Self::serve(("server/workers/copy.ts", Self::SLOW), &jobs).await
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
            port: Some(0),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application,
            secret: String::from(BackendServer::SECRET),
            port: 0,
            life: Arc::new(BackendLife::new()),
            floors: kyckr::OperatorFloors::default(),
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    pub(crate) async fn ask(&self, verb: &str, path: &str, key: &str, body: &str) -> (u16, String) {
        let raw = format!(
            "{verb} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("connect");
        let raw = BackendServer::with_secret(&raw);
        stream.write_all(raw.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Self::DEADLINE, stream.read_to_end(&mut answer))
            .await
            .expect("answer in time")
            .expect("read");
        let answer = String::from_utf8_lossy(&answer).into_owned();
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        let status = head[9..12].parse::<u16>().expect("status");
        (status, body.to_owned())
    }

    async fn start(&self, key: &str) -> String {
        let (status, body) = self.ask("POST", "/copies", key, Self::INPUT).await;
        assert_eq!(status, 202, "{body}");
        let value: Value = serde_json::from_str(&body).expect("json");
        value["id"].as_str().expect("id").to_owned()
    }

    pub(crate) async fn stop(&self, key: &str, id: &str) -> (u16, String) {
        self.ask("POST", "/copies/stop", key, &format!("\"{id}\""))
            .await
    }

    pub(crate) async fn list(&self, key: &str) -> Vec<Value> {
        let (status, body) = self.ask("GET", "/copies", key, "").await;
        assert_eq!(status, 200, "{body}");
        assert!(!body.contains("input-secret"), "{body}");
        serde_json::from_str(&body).expect("list")
    }

    async fn ids(&self, key: &str) -> Vec<String> {
        let list = self.list(key).await;
        list.iter()
            .filter_map(|job| job["id"].as_str().map(str::to_owned))
            .collect()
    }

    pub(crate) async fn ended(&self, key: &str) -> Value {
        let end = tokio::time::Instant::now() + Self::DEADLINE;
        while tokio::time::Instant::now() < end {
            let job = self.list(key).await.remove(0);
            if job["ended"].is_u64() {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the job did not end");
    }

    pub(crate) fn records(&self) -> usize {
        std::fs::read_dir(self.root.path().join("data/jobs/records")).map_or(0, Iterator::count)
    }
}

#[tokio::test]
async fn a_signed_in_caller_lists_only_their_own_jobs_and_an_admin_lists_all() {
    let app = PersonalJobs::slow().await;
    let adas = app.start("ada").await;
    let bobs = app.start("bob").await;
    assert_eq!(app.ids("ada").await, vec![adas.clone()]);
    assert_eq!(app.ids("bob").await, vec![bobs.clone()]);
    assert_eq!(app.ids("eve").await, Vec::<String>::new());
    let mut all = app.ids("boss").await;
    let mut both = vec![adas, bobs];
    all.sort();
    both.sort();
    assert_eq!(all, both);
}

#[tokio::test]
async fn a_stop_of_the_job_of_another_person_answers_like_an_unknown_job() {
    let app = PersonalJobs::slow().await;
    let adas = app.start("ada").await;
    let (status, theirs) = app.stop("bob", &adas).await;
    let (missing_status, missing) = app.stop("bob", "nothere").await;
    assert_eq!((status, missing_status), (404, 404));
    assert_eq!(
        theirs.replace(&adas, "ID"),
        missing.replace("nothere", "ID")
    );
    assert!(app.list("ada").await[0]["ended"].is_null());
    assert_eq!(app.stop("ada", &adas).await.0, 200);
    assert_eq!(app.ended("ada").await["state"], "stopped");
}

#[tokio::test]
async fn a_caller_clears_only_their_own_finished_jobs_and_an_admin_clears_all() {
    let app = PersonalJobs::slow().await;
    let done = app.start("ada").await;
    let bobs = app.start("bob").await;
    app.stop("ada", &done).await;
    app.stop("bob", &bobs).await;
    app.ended("ada").await;
    app.ended("bob").await;
    let running = app.start("ada").await;
    let (status, body) = app.ask("POST", "/copies/clear", "ada", "").await;
    assert_eq!(
        (status, body.as_str()),
        (200, r#"{"cleared":1,"job":"copy"}"#)
    );
    assert_eq!(app.ids("ada").await, vec![running.clone()]);
    assert_eq!(app.ids("bob").await, vec![bobs]);
    let (_, body) = app.ask("POST", "/copies/clear", "boss", "").await;
    assert_eq!(body, r#"{"cleared":1,"job":"copy"}"#);
    assert_eq!(app.ids("boss").await, vec![running]);
}

#[tokio::test]
async fn an_admin_stops_the_job_of_another_person() {
    let app = PersonalJobs::slow().await;
    let adas = app.start("ada").await;
    assert_eq!(app.stop("boss", &adas).await.0, 200);
    assert_eq!(app.ended("ada").await["state"], "stopped");
}

#[tokio::test]
async fn without_an_admin_role_in_the_settings_nobody_sees_the_jobs_of_others() {
    let worker = ("server/workers/copy.ts", PersonalJobs::SLOW);
    let app = PersonalJobs::serve(worker, &json!({})).await;
    let adas = app.start("ada").await;
    assert_eq!(app.ids("boss").await, Vec::<String>::new());
    assert_eq!(app.stop("boss", &adas).await.0, 404);
    assert_eq!(app.list("ada").await[0].get("title"), None);
}

#[tokio::test]
async fn a_caller_without_a_user_or_id_cannot_start_a_job_but_a_number_is_an_id() {
    let app = PersonalJobs::slow().await;
    let (status, body) = app
        .ask("POST", "/copies", "unnamed", PersonalJobs::INPUT)
        .await;
    assert_eq!(status, 403, "{body}");
    assert_eq!(app.records(), 0);
    let numbered = app.start("numbered").await;
    assert_eq!(app.ids("numbered").await, vec![numbered]);
    assert_eq!(app.ids("7").await, Vec::<String>::new());
}

#[tokio::test]
async fn a_list_shows_the_title_and_the_text_of_a_thrown_error() {
    let jobs = json!({ "titlefield": "title" });
    let worker = ("server/workers/copy.ts", PersonalJobs::THROWS);
    let app = PersonalJobs::serve(worker, &jobs).await;
    app.start("ada").await;
    let job = app.ended("ada").await;
    assert_eq!(job["state"], "failed", "{job}");
    assert_eq!(job["title"], "Copy 3 items", "{job}");
    assert_eq!(job["error"], "the disk is full", "{job}");
}

#[tokio::test]
async fn a_go_job_reads_its_own_id_and_its_returned_error_is_the_failure_text() {
    let worker = ("server/workers/copy.go", PersonalJobs::GO_FAILS);
    let app = PersonalJobs::serve(worker, &json!({})).await;
    let id = app.start("ada").await;
    let job = app.ended("ada").await;
    assert_eq!(job["state"], "failed", "{job}");
    assert_eq!(job["error"], format!("the disk is full: {id}"), "{job}");
}
