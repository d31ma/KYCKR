use super::JobProgressLanguages;

struct Kotlin;

impl Kotlin {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "kt",
        programs: &[("java", "-version"), ("kotlinc", "-version")],
        worker: r#"object Handler {
    @JvmStatic fun POST(): Any? {
        JobProgress.report(3, 9, "bytes", "copying")
        JobProgress.report(4, 9, "bytes", "copying")
        JobProgress.report(9, 9, "bytes", "")
        return mapOf("failed" to false)
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: kotlin has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Kotlin::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: kotlin has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Kotlin::LANGUAGE.does_nothing_outside_a_job().await;
}
