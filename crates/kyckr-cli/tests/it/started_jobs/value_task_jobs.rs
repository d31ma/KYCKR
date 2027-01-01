use super::StartedJobs;
use crate::backend_support::TestResult;
use crate::one_test_per_case::one_test_per_case;
use serde_json::Value;
use std::error::Error;

struct ValueTaskJobs;

impl ValueTaskJobs {
    const LANGUAGES: [&'static str; 2] = ["cs", "fs"];
    const FAILS_AFTER_ITS_WAIT: [(&'static str, &'static str); 2] = [
        (
            "cs",
            r#"using System.Threading.Tasks;

[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]
public static class Handler
{
    public static async ValueTask POST()
    {
        await Task.Delay(200);
        throw new System.InvalidOperationException("the source is away");
    }
}
"#,
        ),
        (
            "fs",
            r#"open System.Threading.Tasks

[<Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})>]
type Handler() =
    static member POST() : ValueTask =
        let copying : Task<unit> =
            task {
                do! Task.Delay(200)
                return failwith "the source is away"
            }
        ValueTask(copying)
"#,
        ),
    ];

    fn job(language: &str) -> Result<&'static str, Box<dyn Error>> {
        Self::FAILS_AFTER_ITS_WAIT
            .iter()
            .find(|(extension, _)| *extension == language)
            .map(|(_, job)| *job)
            .ok_or_else(|| format!("no value task job for {language}").into())
    }

    fn first_ended(jobs: &StartedJobs) -> Result<Value, Box<dyn Error>> {
        let started = std::time::Instant::now();
        while started.elapsed() < StartedJobs::LIMIT {
            let ended = jobs
                .records()?
                .into_iter()
                .find(|record| record["ended"].is_u64());
            if let Some(record) = ended {
                return Ok(record);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(format!("no run ended: {:?}", jobs.records()?).into())
    }
}

fn a_late_failure_is_saved(language: &str) {
    let ran = failed_after_its_wait(language);
    assert!(ran.is_ok(), "{ran:?}");
}

fn failed_after_its_wait(language: &str) -> TestResult {
    if !StartedJobs::usable(language)? {
        return Ok(());
    }
    let jobs = StartedJobs::with_job(language, ValueTaskJobs::job(language)?)?;
    let (backend, _port) = jobs.project.ready(&[])?;
    let first = ValueTaskJobs::first_ended(&jobs)?;
    let _lines = StartedJobs::stopped(backend)?;
    assert_eq!(first["state"], "failed", "{first}");
    Ok(())
}

one_test_per_case!(
    a_job_that_fails_inside_its_value_task_is_saved_as_failed,
    a_late_failure_is_saved,
    all ValueTaskJobs::LANGUAGES,
    [in_csharp => "cs", in_fsharp => "fs"]
);
