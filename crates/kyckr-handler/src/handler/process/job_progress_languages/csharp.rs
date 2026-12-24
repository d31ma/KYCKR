use super::JobProgressLanguages;

struct Csharp;

impl Csharp {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "cs",
        programs: &[("dotnet", "--version")],
        worker: r#"static class Handler
{
    public static object POST()
    {
        JobProgress.Report(3, 9, "bytes", "copying");
        JobProgress.Report(4, 9, "bytes", "copying");
        JobProgress.Report(9, 9, "bytes", "");
        return new { failed = false };
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: csharp has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Csharp::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: csharp has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Csharp::LANGUAGE.does_nothing_outside_a_job().await;
}
