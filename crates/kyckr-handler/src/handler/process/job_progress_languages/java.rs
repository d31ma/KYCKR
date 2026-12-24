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
    const PACED: JobProgressLanguages = JobProgressLanguages {
        extension: "java",
        programs: Java::LANGUAGE.programs,
        worker: r#"class Handler {
    static Object POST() throws Exception {
        var report = java.nio.file.Path.of(System.getenv("KYCKR_JOB_PROGRESS"));
        JobProgress.report(3, 9, "bytes", "copying");
        report.toFile().setLastModified(System.currentTimeMillis() + 60000);
        JobProgress.report(4, 9, "bytes", "copying");
        String fresh = java.nio.file.Files.readString(report);
        report.toFile().setLastModified(System.currentTimeMillis() - 60000);
        JobProgress.report(5, 9, "bytes", "copying");
        String later = java.nio.file.Files.readString(report);
        report.toFile().setLastModified(System.currentTimeMillis() + 60000);
        JobProgress.report(9, 9, "bytes", "");
        boolean paced = fresh.contains("\"done\":3") && fresh.contains("\"text\":\"copying\"") && later.contains("\"done\":5");
        return java.util.Map.of("failed", !paced);
    }
}
"#,
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Java::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Java::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_fresh_report_stays_until_it_is_old_or_the_work_is_done() {
    Java::PACED.reports_to_the_named_file().await;
}
