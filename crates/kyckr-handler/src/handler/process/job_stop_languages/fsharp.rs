use super::JobStopLanguages;

struct Fsharp;

impl Fsharp {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "fs",
        programs: &[("dotnet", "--version")],
        tells_its_id: r#"type Handler() =
    static member POST() : obj =
        box {| id = (if JobProgress.Stopped() then "stopped" else JobProgress.JobId()) |}
"#,
        cleans_up: r#"type Handler() =
    static member POST() : obj =
        let progress = System.Environment.GetEnvironmentVariable("KYCKR_JOB_PROGRESS")
        System.IO.File.WriteAllText(progress + ".started", "")
        while not (JobProgress.Stopped()) do
            System.Threading.Thread.Sleep(20)
        System.IO.File.WriteAllText(progress + ".cleaned", "")
        box {| cleaned = true |}
"#,
        fails: r#"type Handler() =
    static member POST() : obj =
        failwith "the disk is full"
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-204: an F# job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Fsharp::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: an F# job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Fsharp::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: an F# job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Fsharp::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: an F# job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Fsharp::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
