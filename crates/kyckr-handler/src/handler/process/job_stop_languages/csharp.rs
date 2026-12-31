use super::JobStopLanguages;

struct Csharp;

impl Csharp {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "cs",
        programs: &[("dotnet", "--version")],
        tells_its_id: r#"static class Handler
{
    public static object POST()
    {
        return new { id = JobProgress.Stopped() ? "stopped" : JobProgress.JobId() };
    }
}
"#,
        cleans_up: r#"static class Handler
{
    public static object POST()
    {
        var progress = System.Environment.GetEnvironmentVariable("KYCKR_JOB_PROGRESS");
        System.IO.File.WriteAllText(progress + ".started", "");
        while (!JobProgress.Stopped())
        {
            System.Threading.Thread.Sleep(20);
        }
        System.IO.File.WriteAllText(progress + ".cleaned", "");
        return new { cleaned = true };
    }
}
"#,
        fails: r#"static class Handler
{
    public static object POST()
    {
        throw new System.InvalidOperationException("the disk is full");
    }
}
"#,
    };

    const FAILS_AFTER_A_WAIT: JobStopLanguages = JobStopLanguages {
        fails: r#"static class Handler
{
    public static async System.Threading.Tasks.Task<object> POST()
    {
        await System.Threading.Tasks.Task.Delay(20);
        throw new System.InvalidOperationException("the disk is full");
    }
}
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Csharp::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Csharp::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Csharp::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Csharp::LANGUAGE.a_failed_job_shows_its_error_text().await;
}

#[tokio::test]
async fn a_job_that_fails_after_a_wait_shows_its_error_text() {
    Csharp::FAILS_AFTER_A_WAIT
        .a_failed_job_shows_its_error_text()
        .await;
}
