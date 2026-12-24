use super::JobProgressLanguages;

struct Groovy;

impl Groovy {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "groovy",
        programs: &[("java", "-version"), ("groovyc", "--version")],
        worker: r#"class Handler {
    static Object POST() {
        JobProgress.report(3, 9, "bytes", "copying")
        JobProgress.report(4, 9, "bytes", "copying")
        JobProgress.report(9, 9, "bytes", "")
        return [failed: false]
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: groovy has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Groovy::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: groovy has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Groovy::LANGUAGE.does_nothing_outside_a_job().await;
}
