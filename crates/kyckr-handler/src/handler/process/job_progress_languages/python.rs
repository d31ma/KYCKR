use super::JobProgressLanguages;

struct Python;

impl Python {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "py",
        programs: &[("python3", "--version")],
        worker: r#"class Handler:
    @staticmethod
    def POST(request):
        JobProgress.report(3, 9, "bytes", "copying")
        JobProgress.report(4, 9, "bytes", "copying")
        JobProgress.report(9, 9, "bytes", "")
        return {"failed": False}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: python has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Python::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: python has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Python::LANGUAGE.does_nothing_outside_a_job().await;
}
