use super::JobProgressLanguages;

struct Java;

impl Java {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "java",
        programs: &[("java", "-version"), ("javac", "-version")],
        worker: r#"class Handler {
    static Object POST() throws Exception {
        JobProgress.report(3, 9, "bytes", "copying");
        JobProgress.report(4, 9, "bytes", "copying");
        JobProgress.report(9, 9, "bytes", "");
        return java.util.Map.of("failed", false);
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: java has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Java::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: java has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Java::LANGUAGE.does_nothing_outside_a_job().await;
}
