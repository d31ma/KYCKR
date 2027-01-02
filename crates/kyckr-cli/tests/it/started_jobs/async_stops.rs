use super::StartedJobs;
use crate::backend_support::TestResult;
use crate::one_test_per_case::one_test_per_case;
use crate::served_project::ProbeProject;
use serde_json::Value;
use std::error::Error;

struct AsyncStops {
    extension: &'static str,
    controller: (&'static str, &'static str),
}

impl AsyncStops {
    const LANGUAGES: [&'static str; 2] = ["cs", "fs"];
    const JOB_SECONDS: &'static str = "50";
    const START: &'static str = "/copying";
    const STOPS: [&'static str; 2] = ["/copying/task", "/copying/value"];
    const ACCEPTED: &'static str = "HTTP/1.1 202 Accepted";
    const MISSING: &'static str = "HTTP/1.1 404 Not Found";
    const OWNER: &'static str = "ada";
    const STRANGER: &'static str = "eve";

    const CSHARP: Self = Self {
        extension: "cs",
        controller: (
            "server/controllers/CopyingController.cs",
            r#"using System.Threading.Tasks;
using Models;

[RequestRoute("/copying")]
[SignedIn]
class CopyingController
{
    [PostRoute]
    [StartsJob("copy")]
    public Copy PostCopy()
    {
        return new Copy("long copy");
    }

    [PostRoute("/task/{id}")]
    [StopsJob("copy")]
    public async Task<string> PostTask([FromPath] string id)
    {
        await Task.Delay(50);
        return id;
    }

    [PostRoute("/value/{id}")]
    [StopsJob("copy")]
    public async ValueTask<string> PostValue([FromPath] string id)
    {
        await Task.Delay(50);
        return id;
    }
}
"#,
        ),
    };

    const FSHARP: Self = Self {
        extension: "fs",
        controller: (
            "server/controllers/CopyingController.fs",
            r#"open System.Threading.Tasks
open Models

[<RequestRoute("/copying")>]
[<SignedIn>]
type CopyingController() =
    [<PostRoute>]
    [<StartsJob("copy")>]
    member this.PostCopy() : Copy = { Title = "long copy" }

    [<PostRoute("/task/{id}")>]
    [<StopsJob("copy")>]
    member this.PostTask([<FromPath>] id: string) : Task<string> =
        task {
            do! Task.Delay(50)
            return id
        }

    [<PostRoute("/value/{id}")>]
    [<StopsJob("copy")>]
    member this.PostValue([<FromPath>] id: string) : ValueTask<string> =
        ValueTask<string>(
            task {
                do! Task.Delay(50)
                return id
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

    fn with_controller(&self) -> Result<StartedJobs, Box<dyn Error>> {
        let texts = StartedJobs::language(self.extension)?;
        let job = texts.job.replace("__SECONDS__", Self::JOB_SECONDS);
        let jobs = StartedJobs::with_job_of(texts, &job)?;
        let (path, controller) = self.controller;
        std::fs::write(jobs.project.root()?.join(path), controller)?;
        Ok(jobs)
    }

    fn asked(
        jobs: &StartedJobs,
        port: u16,
        path: &str,
        caller: &str,
    ) -> Result<(String, String), Box<dyn Error>> {
        let headers = [("x-key", caller), ("content-length", "0")];
        let answer = jobs.project.post(port, path, &headers)?;
        ProbeProject::status_and_body(&answer)
    }

    fn started(jobs: &StartedJobs, port: u16) -> Result<String, Box<dyn Error>> {
        let (status, body) = Self::asked(jobs, port, Self::START, Self::OWNER)?;
        assert_eq!(status, Self::ACCEPTED, "{body}");
        let _running = jobs.wait_for("running", 1)?;
        let answer: Value = serde_json::from_str(&body)?;
        Ok(answer["id"].as_str().ok_or("no job id")?.to_owned())
    }
}

fn a_waiting_route_stops_its_job(language: &str) {
    let ran = stopped_by_a_waiting_route(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn stopped_by_a_waiting_route(language: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let jobs = AsyncStops::of(language)?.with_controller()?;
    let (backend, port) = jobs.project.ready(&[])?;
    for (path, count) in AsyncStops::STOPS.into_iter().zip(1..) {
        let stop = format!("{path}/{}", AsyncStops::started(&jobs, port)?);
        let (refused, body) = AsyncStops::asked(&jobs, port, &stop, AsyncStops::STRANGER)?;
        assert_eq!(refused, AsyncStops::MISSING, "{path}: {body}");
        let (status, body) = AsyncStops::asked(&jobs, port, &stop, AsyncStops::OWNER)?;
        assert_eq!(status, ProbeProject::OK, "{path}: {body}");
        let _stopped = jobs.wait_for("stopped", count)?;
    }
    let _lines = StartedJobs::stopped(backend)?;
    Ok(())
}

one_test_per_case!(
    a_route_that_waits_stops_the_job_of_its_caller_only,
    a_waiting_route_stops_its_job,
    all AsyncStops::LANGUAGES,
    [in_csharp => "cs", in_fsharp => "fs"]
);
