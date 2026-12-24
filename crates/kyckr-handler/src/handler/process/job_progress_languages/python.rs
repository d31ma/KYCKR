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

    const ONE_REPORT: JobProgressLanguages = JobProgressLanguages {
        worker: r#"class Handler:
    @staticmethod
    def POST(request):
        JobProgress.report(3, 9, "bytes", "copying")
        return {"failed": False}
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Python::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Python::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_keeps_its_note() {
    Python::ONE_REPORT.keeps_the_note().await;
}

#[tokio::test]
async fn a_report_soon_after_another_is_not_written() {
    Python::ONE_REPORT
        .skips_a_report_that_comes_too_soon()
        .await;
}
