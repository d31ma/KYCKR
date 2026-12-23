use crate::backend_support::{RunningBackend, TestResult};
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::process_tree::ProcessTree;
use crate::served_project::ProbeProject;
use serde_json::{Value, json};
use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct StartedJobs {
    project: ProbeProject,
}

impl StartedJobs {
    const LANGUAGES: [&'static str; 2] = ["go", "ts"];
    const DEADLINE_SECONDS: u64 = 4;
    const JOB_SECONDS: u64 = 9;
    const LIMIT: Duration = Duration::from_mins(2);
    const QUIET: Duration = Duration::from_secs(4);
    const STOP_LIMIT: Duration = Duration::from_secs(10);
    const RECORDS: &'static str = "data/jobs/records";
    const SAVED: &'static str = "json";
    const RUNS: &'static str = "runs.txt";
    const RUNS_MARK: &'static str = "__RUNS__";
    const BY_WORKER: &'static str = "worker:beat";
    const BY_SERVER: &'static str = "server:start";
    const NOT_AGAIN: &'static str = "is not started again";
    const WORKER_FAILED: &'static str = "\"diagnostic_codes\":[\"KY2104\"]";
    const SHARED: [(&'static str, &'static str); 5] = [
        ("server/roles/Admin.js", "export default class Admin {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return { user: key, roles: key === 'boss' ? ['Admin'] : [] }\n  }\n}\n",
        ),
        (
            "server/controllers/CopyListController.js",
            "@RequestRoute(\"/copies\")\n@SignedIn\nexport class CopyListController {\n  /** @returns {Object[]} */\n  @GetRoute\n  getCopies(@FromJobs(\"copy\") copies) {\n    return copies\n  }\n}\n",
        ),
        (
            "server/models/Copy.ts",
            "export interface Copy {\n  title: string;\n}\n",
        ),
        (
            "server/models/Copy.go",
            "type Copy struct {\n\tTitle string `json:\"title\"`\n}\n",
        ),
    ];
    const GO_WORKER: &'static str = "import \"os\"\n\n// @Schedule({\"fixedDelaySeconds\":1,\"initialDelaySeconds\":0})\ntype Handler struct{}\n\n// @StartsJob(\"copy\")\nfunc (handler Handler) POST() (*Copy, error) {\n\tif failure := handler.count(); failure != nil {\n\t\treturn nil, failure\n\t}\n\treturn __ANSWER__\n}\n\nfunc (Handler) count() error {\n\tfile, failure := os.OpenFile(\"__RUNS__\", os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600)\n\tif failure != nil {\n\t\treturn failure\n\t}\n\tdefer file.Close()\n\t_, failure = file.WriteString(\"run\\n\")\n\treturn failure\n}\n";
    const TS_WORKER: &'static str = "import { appendFileSync } from 'node:fs'\n\n@Schedule({\"fixedDelaySeconds\":1,\"initialDelaySeconds\":0})\nexport class Handler {\n  @StartsJob(\"copy\")\n  static POST(): Copy | null {\n    appendFileSync('__RUNS__', 'run\\n')\n    return __ANSWER__\n  }\n}\n";
    const GO_REFUSES: &'static str = "&Copy{Title: \"night copy\"}, os.ErrClosed";
    const GO_JOB: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":60,\"mostatonce\":1,\"mostwaiting\":1})\ntype Handler struct{}\n\nfunc (Handler) POST(copied Copy) (Copy, error) {\n\ttime.Sleep(__SECONDS__ * time.Second)\n\treturn copied, nil\n}\n";
    const TS_JOB: &'static str = "@Job({\"mostseconds\":60,\"mostatonce\":1,\"mostwaiting\":1})\nexport class Handler {\n  static async POST(copied: Copy) {\n    await new Promise((done) => setTimeout(done, __SECONDS__000))\n    return copied\n  }\n}\n";
    const GO_FAILS: &'static str = "import \"errors\"\n\n// @Job({\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":1})\ntype Handler struct{}\n\nfunc (Handler) POST() error {\n\treturn errors.New(\"the source is away\")\n}\n";
    const TS_FAILS: &'static str = "@Job({\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":1})\nexport class Handler {\n  static POST() {\n    throw new Error('the source is away')\n  }\n}\n";
    const TS_ENDS: &'static str = "@Job({\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":1})\nexport class Handler {\n  static POST() {\n    return { ok: true }\n  }\n}\n";
    const GO_RUNS_LONG: &'static str = "import \"time\"\n\n// @Job({\"mostseconds\":600,\"startwithserver\":true,\"restartafterseconds\":1})\ntype Handler struct{}\n\nfunc (Handler) POST() (string, error) {\n\ttime.Sleep(300 * time.Second)\n\treturn \"\", nil\n}\n";
    const TS_WAITS_LONG: &'static str = "@Job({\"mostseconds\":60,\"startwithserver\":true,\"restartafterseconds\":3600})\nexport class Handler {\n  static POST() {\n    throw new Error('the source is away')\n  }\n}\n";

    fn usable(language: &str) -> bool {
        let program = match language {
            "go" => ("go", "version"),
            _ => ("node", "--version"),
        };
        HandlerToolchain::checked(program.0, program.1)
    }

    fn with_job(language: &str, job: &str) -> Result<Self, Box<dyn Error>> {
        let application = json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "handlers": {
                "deadlineseconds": Self::DEADLINE_SECONDS,
                "jobs": { "adminrole": "Admin", "titlefield": "title", "mostrestarts": 2 }
            }
        })
        .to_string();
        let path = format!("server/workers/copy.{language}");
        let mut files = Self::SHARED.to_vec();
        files.push(("server/application.json", &application));
        files.push((&path, job));
        Ok(Self {
            project: ProbeProject::server_only(&files)?,
        })
    }

    fn with_worker(language: &str, answer: &str) -> Result<Self, Box<dyn Error>> {
        let (worker, job) = match language {
            "go" => (Self::GO_WORKER, Self::GO_JOB),
            _ => (Self::TS_WORKER, Self::TS_JOB),
        };
        let job = job.replace("__SECONDS__", &Self::JOB_SECONDS.to_string());
        let started = Self::with_job(language, &job)?;
        let runs = started.runs_file()?.to_string_lossy().into_owned();
        let worker = worker
            .replace(Self::RUNS_MARK, &runs)
            .replace("__ANSWER__", answer);
        let path = format!("server/workers/beat.{language}");
        std::fs::write(started.project.root()?.join(path), worker)?;
        Ok(started)
    }

    fn copy(language: &str) -> &'static str {
        match language {
            "go" => "&Copy{Title: \"night copy\"}, nil",
            _ => "{ title: 'night copy' }",
        }
    }

    fn nothing(language: &str) -> &'static str {
        match language {
            "go" => "nil, nil",
            _ => "null",
        }
    }

    fn runs_file(&self) -> Result<PathBuf, Box<dyn Error>> {
        Ok(self.project.root()?.join(Self::RUNS))
    }

    fn worker_runs(&self) -> usize {
        self.runs_file()
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map_or(0, |text| text.lines().count())
    }

    fn records(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let Ok(folder) = std::fs::read_dir(self.project.root()?.join(Self::RECORDS)) else {
            return Ok(Vec::new());
        };
        let mut records: Vec<Value> = folder
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|name| name == Self::SAVED))
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .filter_map(|text| serde_json::from_str(&text).ok())
            .collect();
        records.sort_by_key(|record| (record["created"].as_u64(), record["ended"].as_u64()));
        Ok(records)
    }

    fn in_state(&self, state: &str) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut records = self.records()?;
        records.retain(|record| record["state"] == state);
        Ok(records)
    }

    fn wait_for(&self, state: &str, count: usize) -> Result<Vec<Value>, Box<dyn Error>> {
        let started = Instant::now();
        while started.elapsed() < Self::LIMIT {
            let found = self.in_state(state)?;
            if found.len() >= count {
                return Ok(found);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(format!("no {count} {state} runs: {:?}", self.records()?).into())
    }

    fn wait_for_worker_runs(&self, count: usize) -> TestResult {
        let started = Instant::now();
        while started.elapsed() < Self::LIMIT {
            if self.worker_runs() >= count {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(format!("the worker ran {} times", self.worker_runs()).into())
    }

    fn listed(&self, port: u16, key: &str) -> Result<Vec<Value>, Box<dyn Error>> {
        let answer = self.project.get(port, "/copies", &[("x-key", key)])?;
        let (status, body) = ProbeProject::status_and_body(&answer)?;
        assert_eq!(status, ProbeProject::OK, "{answer}");
        Ok(serde_json::from_str(&body)?)
    }

    fn operator(&self, arguments: &[&str]) -> Result<String, Box<dyn Error>> {
        let mut command = self.project.tool_command(&["jobs"]);
        command
            .args(arguments)
            .arg(self.project.root()?)
            .stdout(std::process::Stdio::piped());
        let output = command.output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(String::from_utf8(output.stdout)?)
    }

    fn stopped(mut backend: RunningBackend) -> Result<String, Box<dyn Error>> {
        RunningBackend::terminate(backend.pid());
        let exited = backend.exit_within(Self::STOP_LIMIT)?;
        let lines = backend.all_lines().join("\n");
        assert_eq!(exited.and_then(|status| status.code()), Some(0), "{lines}");
        Ok(lines)
    }

    fn seconds(record: &Value, field: &str) -> u64 {
        record[field].as_u64().unwrap_or_default()
    }
}

fn a_worker_starts_a_long_job(language: &str) {
    let ran = started_long_job(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_long_job(language: &str) -> TestResult {
    if !StartedJobs::usable(language) {
        return Ok(());
    }
    let jobs = StartedJobs::with_worker(language, StartedJobs::copy(language))?;
    let (backend, port) = jobs.project.ready(&[])?;
    let done = jobs.wait_for("done", 1)?.remove(0);
    let ran = StartedJobs::seconds(&done, "ended") - StartedJobs::seconds(&done, "started");
    assert!(ran > StartedJobs::DEADLINE_SECONDS, "{done}");
    assert_eq!(done["owner"], StartedJobs::BY_WORKER, "{done}");
    assert_eq!(done["title"], "night copy", "{done}");
    assert!(jobs.worker_runs() > 3, "{} runs", jobs.worker_runs());
    assert!(jobs.records()?.len() <= 3, "{:?}", jobs.records()?);
    assert!(jobs.listed(port, "ada")?.is_empty());
    assert!(!jobs.listed(port, "boss")?.is_empty());
    let lines = StartedJobs::stopped(backend)?;
    assert!(!lines.contains("KY2234"), "{lines}");
    Ok(())
}

one_test_per_case!(
    a_worker_starts_a_job_that_outlives_it_and_a_full_job_is_quiet,
    a_worker_starts_a_long_job,
    all StartedJobs::LANGUAGES,
    [
        in_go => "go",
        in_typescript => "ts",
    ]
);

fn an_empty_value_starts_nothing(language: &str) {
    let ran = started_nothing(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_nothing(language: &str) -> TestResult {
    if !StartedJobs::usable(language) {
        return Ok(());
    }
    let jobs = StartedJobs::with_worker(language, StartedJobs::nothing(language))?;
    let (backend, _port) = jobs.project.ready(&[])?;
    jobs.wait_for_worker_runs(3)?;
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(jobs.records()?, Vec::<Value>::new(), "{lines}");
    Ok(())
}

one_test_per_case!(
    a_worker_that_returns_an_empty_value_starts_no_job,
    an_empty_value_starts_nothing,
    all StartedJobs::LANGUAGES,
    [
        in_go => "go",
        in_typescript => "ts",
    ]
);

#[test]
fn a_go_worker_that_returns_a_model_and_an_error_starts_no_job() -> TestResult {
    if !StartedJobs::usable("go") {
        return Ok(());
    }
    let jobs = StartedJobs::with_worker("go", StartedJobs::GO_REFUSES)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    jobs.wait_for_worker_runs(3)?;
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(jobs.records()?, Vec::<Value>::new(), "{lines}");
    assert!(lines.contains(StartedJobs::WORKER_FAILED), "{lines}");
    Ok(())
}

fn a_failed_job_restarts(language: &str) {
    let ran = restarted_to_the_limit(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn restarted_to_the_limit(language: &str) -> TestResult {
    if !StartedJobs::usable(language) {
        return Ok(());
    }
    let job = match language {
        "go" => StartedJobs::GO_FAILS,
        _ => StartedJobs::TS_FAILS,
    };
    let jobs = StartedJobs::with_job(language, job)?;
    let (mut backend, port) = jobs.project.ready(&[])?;
    backend.wait_for(StartedJobs::NOT_AGAIN, StartedJobs::LIMIT)?;
    std::thread::sleep(StartedJobs::QUIET);
    let failed = jobs.in_state("failed")?;
    assert_eq!(failed.len(), 3, "{failed:?}");
    assert_eq!(jobs.records()?.len(), 3);
    for record in &failed {
        assert_eq!(record["owner"], StartedJobs::BY_SERVER, "{record}");
        assert_eq!(record["error"], "the source is away", "{record}");
    }
    assert!(jobs.listed(port, "ada")?.is_empty());
    assert_eq!(jobs.listed(port, "boss")?.len(), 3);
    let list = jobs.operator(&["list", "--json"])?;
    assert_eq!(list.matches(StartedJobs::BY_SERVER).count(), 3, "{list}");
    let _lines = StartedJobs::stopped(backend)?;
    Ok(())
}

one_test_per_case!(
    a_job_that_starts_with_the_server_restarts_after_a_failure_up_to_the_limit,
    a_failed_job_restarts,
    all StartedJobs::LANGUAGES,
    [
        in_go => "go",
        in_typescript => "ts",
    ]
);

#[test]
fn a_job_that_ended_well_is_not_started_again() -> TestResult {
    let jobs = StartedJobs::with_job("ts", StartedJobs::TS_ENDS)?;
    let (_backend, _port) = jobs.project.ready(&[])?;
    let _done = jobs.wait_for("done", 1)?;
    std::thread::sleep(StartedJobs::QUIET);
    assert_eq!(jobs.records()?.len(), 1, "{:?}", jobs.records()?);
    Ok(())
}

#[test]
fn a_job_that_an_operator_stopped_is_not_started_again() -> TestResult {
    if !StartedJobs::usable("go") {
        return Ok(());
    }
    let jobs = StartedJobs::with_job("go", StartedJobs::GO_RUNS_LONG)?;
    let (_backend, _port) = jobs.project.ready(&[])?;
    let running = jobs.wait_for("running", 1)?.remove(0);
    let id = running["id"].as_str().ok_or("no id")?;
    let _sent = jobs.operator(&["stop", id])?;
    let _stopped = jobs.wait_for("stopped", 1)?;
    std::thread::sleep(StartedJobs::QUIET);
    assert_eq!(jobs.records()?.len(), 1, "{:?}", jobs.records()?);
    Ok(())
}

#[test]
fn a_server_stop_ends_its_job_and_the_next_start_runs_it_again() -> TestResult {
    if !StartedJobs::usable("go") {
        return Ok(());
    }
    let jobs = StartedJobs::with_job("go", StartedJobs::GO_RUNS_LONG)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let _running = jobs.wait_for("running", 1)?;
    std::thread::sleep(StartedJobs::QUIET);
    let processes = ProcessTree::with_descendants(backend.pid())?;
    assert!(processes.len() > 1, "{processes:?}");
    let _lines = StartedJobs::stopped(backend)?;
    let left = ProcessTree::left_running(&processes, StartedJobs::STOP_LIMIT)?;
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(jobs.in_state("interrupted")?.len(), 1);
    let (_backend, _port) = jobs.project.ready(&[])?;
    let _running = jobs.wait_for("running", 1)?;
    assert_eq!(jobs.records()?.len(), 2, "{:?}", jobs.records()?);
    Ok(())
}

#[test]
fn a_server_stops_at_once_while_a_job_waits_for_its_restart() -> TestResult {
    let jobs = StartedJobs::with_job("ts", StartedJobs::TS_WAITS_LONG)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let _failed = jobs.wait_for("failed", 1)?;
    let started = Instant::now();
    let _lines = StartedJobs::stopped(backend)?;
    assert!(started.elapsed() < StartedJobs::STOP_LIMIT);
    assert_eq!(jobs.records()?.len(), 1);
    Ok(())
}
