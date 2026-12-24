use super::JobProgressLanguages;

struct Fsharp;

impl Fsharp {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "fs",
        programs: &[("dotnet", "--version")],
        worker: r#"type Handler() =
    static member POST() : obj =
        JobProgress.Report(3, 9, "bytes", "copying")
        JobProgress.Report(4, 9, "bytes", "copying")
        JobProgress.Report(9, 9, "bytes", "")
        box {| failed = false |}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: fsharp has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Fsharp::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: fsharp has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Fsharp::LANGUAGE.does_nothing_outside_a_job().await;
}
