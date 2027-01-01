use super::StartedJobs;
use crate::backend_support::TestResult;
use crate::one_test_per_case::one_test_per_case;
use crate::served_project::ProbeProject;
use serde_json::Value;
use std::error::Error;

struct AsyncStarts {
    extension: &'static str,
    worker: &'static str,
    throws: &'static str,
    controller: (&'static str, &'static str),
}

impl AsyncStarts {
    const CASES: [(&'static str, &'static str); 4] = [
        ("cs", "Task"),
        ("cs", "ValueTask"),
        ("fs", "Task"),
        ("fs", "ValueTask"),
    ];
    const LANGUAGES: [&'static str; 2] = ["cs", "fs"];
    const OPENINGS: [(&'static str, &'static str); 2] =
        [("Task", "("), ("ValueTask", "ValueTask<Copy option>(")];
    const ACCEPTED: &'static str = "HTTP/1.1 202 Accepted";
    const FAILED: &'static str = "HTTP/1.1 500 Internal Server Error";
    const CALLER: [(&'static str, &'static str); 2] = [("x-key", "ada"), ("content-length", "0")];

    const CSHARP: Self = Self {
        extension: "cs",
        worker: r#"using System.Threading.Tasks;
using Models;

[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
public static class Handler
{
    [StartsJob("copy")]
    public static async __KIND__<Copy?> POST()
    {
        System.IO.File.AppendAllText("__RUNS__", "run\n");
        await Task.Delay(50);
        return __ANSWER__;
    }
}
"#,
        throws: "(Copy?)null ?? throw new System.InvalidOperationException(\"the source is away\")",
        controller: (
            "server/controllers/AskedController.cs",
            r#"using System.Threading.Tasks;
using Models;

[RequestRoute("/asked")]
[SignedIn]
class AskedController
{
    [PostRoute("/task")]
    [StartsJob("copy")]
    public async Task<Copy> PostTask()
    {
        await Task.Yield();
        return new Copy("task copy");
    }

    [PostRoute("/value")]
    [StartsJob("copy")]
    public async ValueTask<Copy> PostValue()
    {
        await Task.Yield();
        return new Copy("value copy");
    }

    [PostRoute("/task/fails")]
    [StartsJob("copy")]
    public async Task<Copy> PostTaskFails()
    {
        await Task.Yield();
        throw new System.InvalidOperationException("the source is away");
    }

    [PostRoute("/value/fails")]
    [StartsJob("copy")]
    public async ValueTask<Copy> PostValueFails()
    {
        await Task.Yield();
        throw new System.InvalidOperationException("the disk is away");
    }
}
"#,
        ),
    };

    const FSHARP: Self = Self {
        extension: "fs",
        worker: r#"open System.Threading.Tasks
open Models

[<Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})>]
type Handler() =
    [<StartsJob("copy")>]
    static member POST() : __KIND__<Copy option> =
        System.IO.File.AppendAllText("__RUNS__", "run\n")
        __OPENING__
            task {
                do! Task.Delay(50)
                return __ANSWER__
            }
        )
"#,
        throws: "failwith \"the source is away\"",
        controller: (
            "server/controllers/AskedController.fs",
            r#"open System.Threading.Tasks
open Models

[<RequestRoute("/asked")>]
[<SignedIn>]
type AskedController() =
    [<PostRoute("/task")>]
    [<StartsJob("copy")>]
    member this.PostTask() : Task<Copy> =
        task {
            do! Task.Yield()
            return { Title = "task copy" }
        }

    [<PostRoute("/value")>]
    [<StartsJob("copy")>]
    member this.PostValue() : ValueTask<Copy> =
        ValueTask<Copy>(
            task {
                do! Task.Yield()
                return { Title = "value copy" }
            }
        )

    [<PostRoute("/task/fails")>]
    [<StartsJob("copy")>]
    member this.PostTaskFails() : Task<Copy> =
        task {
            do! Task.Yield()
            return failwith "the source is away"
        }

    [<PostRoute("/value/fails")>]
    [<StartsJob("copy")>]
    member this.PostValueFails() : ValueTask<Copy> =
        ValueTask<Copy>(
            task {
                do! Task.Yield()
                return failwith "the disk is away"
            }
        )
"#,
        ),
    };

    fn of(language: &str) -> Result<Self, Box<dyn Error>> {
        [Self::CSHARP, Self::FSHARP]
            .into_iter()
            .find(|texts| texts.extension == language)
            .ok_or_else(|| format!("no async texts for {language}").into())
    }

    fn with_job(&self) -> Result<StartedJobs, Box<dyn Error>> {
        let texts = StartedJobs::language(self.extension)?;
        StartedJobs::with_job_of(texts, &texts.job.replace("__SECONDS__", "0"))
    }

    fn with_worker(&self, kind: &str, answer: &str) -> Result<StartedJobs, Box<dyn Error>> {
        let (_, opening) = Self::OPENINGS
            .iter()
            .find(|(named, _)| *named == kind)
            .ok_or("no such task")?;
        let jobs = self.with_job()?;
        let worker = self
            .worker
            .replace(
                StartedJobs::RUNS_MARK,
                &jobs.runs_file()?.to_string_lossy().replace('\\', "/"),
            )
            .replace("__KIND__", kind)
            .replace("__OPENING__", opening)
            .replace("__ANSWER__", answer);
        let path = format!("server/workers/beat.{}", self.extension);
        std::fs::write(jobs.project.root()?.join(path), worker)?;
        Ok(jobs)
    }

    fn with_controller(&self) -> Result<StartedJobs, Box<dyn Error>> {
        let jobs = self.with_job()?;
        let (path, controller) = self.controller;
        std::fs::write(jobs.project.root()?.join(path), controller)?;
        Ok(jobs)
    }

    fn asked(jobs: &StartedJobs, port: u16, path: &str) -> Result<String, Box<dyn Error>> {
        let answer = jobs.project.post(port, path, &Self::CALLER)?;
        Ok(ProbeProject::status_and_body(&answer)?.0)
    }
}

fn a_waiting_worker_starts_its_job((language, kind): (&str, &str)) {
    let ran = started_by_a_waiting_worker(language, kind);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_by_a_waiting_worker(language: &str, kind: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let copy = StartedJobs::language(language)?.copy;
    let jobs = AsyncStarts::of(language)?.with_worker(kind, copy)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let done = jobs.wait_for("done", 1)?.remove(0);
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(done["owner"], StartedJobs::BY_WORKER, "{done}");
    assert_eq!(done["title"], "night copy", "{done}");
    assert!(!lines.contains(StartedJobs::WORKER_FAILED), "{lines}");
    Ok(())
}

one_test_per_case!(
    a_scheduled_worker_that_waits_starts_its_job,
    a_waiting_worker_starts_its_job,
    all AsyncStarts::CASES,
    [
        in_csharp_with_a_task => ("cs", "Task"),
        in_csharp_with_a_value_task => ("cs", "ValueTask"),
        in_fsharp_with_a_task => ("fs", "Task"),
        in_fsharp_with_a_value_task => ("fs", "ValueTask"),
    ]
);

fn an_empty_task_starts_nothing((language, kind): (&str, &str)) {
    let ran = started_by_an_empty_task(language, kind);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_by_an_empty_task(language: &str, kind: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let nothing = StartedJobs::language(language)?.nothing;
    let lines = lines_without_a_job(&AsyncStarts::of(language)?, kind, nothing)?;
    assert!(!lines.contains(StartedJobs::WORKER_FAILED), "{lines}");
    Ok(())
}

fn lines_without_a_job(
    texts: &AsyncStarts,
    kind: &str,
    answer: &str,
) -> Result<String, Box<dyn Error>> {
    let jobs = texts.with_worker(kind, answer)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    jobs.wait_for_worker_runs(3)?;
    let lines = StartedJobs::stopped(backend)?;
    assert_eq!(jobs.records()?, Vec::<Value>::new(), "{lines}");
    Ok(lines)
}

one_test_per_case!(
    a_scheduled_worker_whose_task_has_an_empty_value_starts_no_job,
    an_empty_task_starts_nothing,
    all AsyncStarts::CASES,
    [
        in_csharp_with_a_task => ("cs", "Task"),
        in_csharp_with_a_value_task => ("cs", "ValueTask"),
        in_fsharp_with_a_task => ("fs", "Task"),
        in_fsharp_with_a_value_task => ("fs", "ValueTask"),
    ]
);

fn a_failed_task_starts_nothing((language, kind): (&str, &str)) {
    let ran = started_by_a_failed_task(language, kind);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_by_a_failed_task(language: &str, kind: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let texts = AsyncStarts::of(language)?;
    let lines = lines_without_a_job(&texts, kind, texts.throws)?;
    assert!(lines.contains(StartedJobs::WORKER_FAILED), "{lines}");
    Ok(())
}

one_test_per_case!(
    a_scheduled_worker_whose_task_fails_starts_no_job_and_is_reported,
    a_failed_task_starts_nothing,
    all AsyncStarts::CASES,
    [
        in_csharp_with_a_task => ("cs", "Task"),
        in_csharp_with_a_value_task => ("cs", "ValueTask"),
        in_fsharp_with_a_task => ("fs", "Task"),
        in_fsharp_with_a_value_task => ("fs", "ValueTask"),
    ]
);

fn a_waiting_route_starts_its_job(language: &str) {
    let ran = started_by_a_waiting_route(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn started_by_a_waiting_route(language: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let jobs = AsyncStarts::of(language)?.with_controller()?;
    let (backend, port) = jobs.project.ready(&[])?;
    for path in ["/asked/task/fails", "/asked/value/fails"] {
        let status = AsyncStarts::asked(&jobs, port, path)?;
        assert_eq!(status, AsyncStarts::FAILED, "{path}");
    }
    assert_eq!(jobs.records()?, Vec::<Value>::new());
    for (path, count) in [("/asked/task", 1), ("/asked/value", 2)] {
        let status = AsyncStarts::asked(&jobs, port, path)?;
        assert_eq!(status, AsyncStarts::ACCEPTED, "{path}");
        let _done = jobs.wait_for("done", count)?;
    }
    let records = jobs.records()?;
    let mut titles: Vec<&str> = records
        .iter()
        .filter_map(|record| record["title"].as_str())
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["task copy", "value copy"]);
    let _lines = StartedJobs::stopped(backend)?;
    Ok(())
}

one_test_per_case!(
    a_route_that_waits_starts_its_job_and_a_failed_task_starts_none,
    a_waiting_route_starts_its_job,
    all AsyncStarts::LANGUAGES,
    [in_csharp => "cs", in_fsharp => "fs"]
);
