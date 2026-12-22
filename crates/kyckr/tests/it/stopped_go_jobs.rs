#![allow(clippy::expect_used)]

use crate::jobs_of_a_person::PersonalJobs;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct StoppedGoJob {
    app: PersonalJobs,
    folder: tempfile::TempDir,
    id: String,
}

impl StoppedGoJob {
    const PERSON: &'static str = "ada";
    const HALF: &'static str = "half";
    const SEEN: &'static str = "seen";
    const LIMIT: Duration = Duration::from_mins(2);
    const POLL: Duration = Duration::from_millis(20);
    const SEEN_WITHIN: u128 = 1000;
    const GRACE: Duration = Duration::from_secs(5);
    const GRACE_WITH_ROOM: Duration = Duration::from_secs(15);
    const RECORDS: &'static str = "data/jobs/records";
    const WAITS_FOR_CONTEXT: &'static str = "import (\n\t\"os\"\n\t\"path/filepath\"\n\t\"strconv\"\n\t\"time\"\n)\n\n// @Job({\"mostseconds\":120})\ntype Handler struct{}\n\nfunc (Handler) keep(path string, text string) error {\n\treturn os.WriteFile(path, []byte(text), 0o600)\n}\n\nfunc (handler Handler) POST(copied Copy) (Copy, error) {\n\thalf := filepath.Join(copied.Title, \"half\")\n\tif failure := handler.keep(half, copied.Secret); failure != nil {\n\t\treturn copied, failure\n\t}\n\tstop := JobProgress{}.Context()\n\t<-stop.Done()\n\tseen := strconv.FormatInt(time.Now().UnixMilli(), 10)\n\tif failure := os.Remove(half); failure != nil {\n\t\treturn copied, failure\n\t}\n\tnext := filepath.Join(copied.Title, \"next\")\n\tif failure := handler.keep(next, seen); failure != nil {\n\t\treturn copied, failure\n\t}\n\tif failure := os.Rename(next, filepath.Join(copied.Title, \"seen\")); failure != nil {\n\t\treturn copied, failure\n\t}\n\treturn copied, stop.Err()\n}\n";
    const ASKS_STOPPED: &'static str = "import (\n\t\"os\"\n\t\"path/filepath\"\n\t\"time\"\n)\n\n// @Job({\"mostseconds\":120})\ntype Handler struct{}\n\nfunc (Handler) POST(copied Copy) (Copy, error) {\n\thalf := filepath.Join(copied.Title, \"half\")\n\tif failure := os.WriteFile(half, []byte(copied.Secret), 0o600); failure != nil {\n\t\treturn copied, failure\n\t}\n\tprogress := JobProgress{}\n\tfor !progress.Stopped() {\n\t\ttime.Sleep(20 * time.Millisecond)\n\t}\n\treturn copied, os.Remove(half)\n}\n";
    const IGNORES: &'static str = "import (\n\t\"os\"\n\t\"path/filepath\"\n\t\"strconv\"\n\t\"time\"\n)\n\n// @Job({\"mostseconds\":120})\ntype Handler struct{}\n\nfunc (Handler) POST(copied Copy) (Copy, error) {\n\tnext := filepath.Join(copied.Title, \"next\")\n\tif failure := os.WriteFile(next, []byte(strconv.Itoa(os.Getpid())), 0o600); failure != nil {\n\t\treturn copied, failure\n\t}\n\tif failure := os.Rename(next, filepath.Join(copied.Title, \"half\")); failure != nil {\n\t\treturn copied, failure\n\t}\n\ttime.Sleep(60 * time.Second)\n\treturn copied, nil\n}\n";

    fn usable() -> bool {
        Toolchain::checked("go", ProgramProbe::answers("go", "version"))
    }

    async fn started(worker: &str) -> Self {
        let app = PersonalJobs::serve(("server/workers/copy.go", worker), &json!({})).await;
        let folder = tempfile::tempdir().expect("folder");
        let input = json!({ "title": folder.path(), "secret": "" }).to_string();
        let (status, body) = app.ask("POST", "/copies", Self::PERSON, &input).await;
        assert_eq!(status, 202, "{body}");
        let answer: Value = serde_json::from_str(&body).expect("json");
        let id = answer["id"].as_str().expect("id").to_owned();
        let job = Self { app, folder, id };
        job.wait_until(|| job.path(Self::HALF).exists()).await;
        job
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    async fn wait_until(&self, ready: impl Fn() -> bool) {
        let started = Instant::now();
        while !ready() {
            assert!(started.elapsed() < Self::LIMIT, "it did not happen in time");
            tokio::time::sleep(Self::POLL).await;
        }
    }

    async fn stop(&self) {
        let (status, body) = self.app.stop(Self::PERSON, &self.id).await;
        assert_eq!(status, 200, "{body}");
    }

    async fn ended(&self) -> Value {
        self.app.ended(Self::PERSON).await
    }

    fn now() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_millis()
    }

    fn seen_at(&self) -> u128 {
        std::fs::read_to_string(self.path(Self::SEEN))
            .expect("the job saw the stop")
            .parse()
            .expect("a time")
    }

    fn state(root: &Path) -> Option<String> {
        let folder = std::fs::read_dir(root.join(Self::RECORDS)).ok()?;
        let path = folder
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.extension().is_some_and(|name| name == "json"))?;
        let record: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        record["state"].as_str().map(str::to_owned)
    }

    #[cfg(unix)]
    fn runs(pid: &str) -> bool {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[tokio::test]
async fn a_go_job_sees_its_stop_within_a_second_cleans_up_and_is_stopped() {
    if !StoppedGoJob::usable() {
        return;
    }
    let job = StoppedGoJob::started(StoppedGoJob::WAITS_FOR_CONTEXT).await;
    let asked = StoppedGoJob::now();
    job.stop().await;
    let ended = job.ended().await;
    assert_eq!(ended["state"], "stopped", "{ended}");
    assert_eq!(ended.get("error"), None, "{ended}");
    let waited = job.seen_at().saturating_sub(asked);
    assert!(waited < StoppedGoJob::SEEN_WITHIN, "{waited} ms");
    assert!(!job.path(StoppedGoJob::HALF).exists());
}

#[tokio::test]
async fn a_go_job_that_asks_stopped_and_returns_without_an_error_is_stopped() {
    if !StoppedGoJob::usable() {
        return;
    }
    let job = StoppedGoJob::started(StoppedGoJob::ASKS_STOPPED).await;
    let asked = Instant::now();
    job.stop().await;
    let ended = job.ended().await;
    assert_eq!(ended["state"], "stopped", "{ended}");
    assert!(
        asked.elapsed() < StoppedGoJob::GRACE,
        "{:?}",
        asked.elapsed()
    );
    assert!(!job.path(StoppedGoJob::HALF).exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_go_job_that_ignores_its_stop_is_killed_after_the_grace_time() {
    if !StoppedGoJob::usable() {
        return;
    }
    let job = StoppedGoJob::started(StoppedGoJob::IGNORES).await;
    let pid = std::fs::read_to_string(job.path(StoppedGoJob::HALF)).expect("pid");
    assert!(StoppedGoJob::runs(&pid));
    let asked = Instant::now();
    job.stop().await;
    let ended = job.ended().await;
    let waited = asked.elapsed();
    assert_eq!(ended["state"], "stopped", "{ended}");
    assert!(waited >= StoppedGoJob::GRACE, "{waited:?}");
    assert!(waited < StoppedGoJob::GRACE_WITH_ROOM, "{waited:?}");
    assert!(!StoppedGoJob::runs(&pid), "{pid} still runs");
}

#[tokio::test]
async fn a_server_shutdown_reaches_a_go_job_and_the_job_cleans_up() {
    if !StoppedGoJob::usable() {
        return;
    }
    let job = StoppedGoJob::started(StoppedGoJob::WAITS_FOR_CONTEXT).await;
    let StoppedGoJob { app, folder, id: _ } = job;
    let PersonalJobs { root, running, .. } = app;
    running.send(()).expect("the server runs");
    let started = Instant::now();
    while StoppedGoJob::state(root.path()).as_deref() != Some("interrupted") {
        assert!(started.elapsed() < StoppedGoJob::GRACE_WITH_ROOM);
        tokio::time::sleep(StoppedGoJob::POLL).await;
    }
    assert!(folder.path().join(StoppedGoJob::SEEN).exists());
    assert!(!folder.path().join(StoppedGoJob::HALF).exists());
}
