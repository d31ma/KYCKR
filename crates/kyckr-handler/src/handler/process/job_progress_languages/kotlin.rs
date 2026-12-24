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
    const PACED: JobProgressLanguages = JobProgressLanguages {
        extension: "kt",
        programs: Kotlin::LANGUAGE.programs,
        worker: r#"object Handler {
    @JvmStatic fun POST(): Any? {
        val report = java.io.File(System.getenv("KYCKR_JOB_PROGRESS"))
        JobProgress.report(3, 9, "bytes", "copying")
        report.setLastModified(System.currentTimeMillis() + 60000)
        JobProgress.report(4, 9, "bytes", "copying")
        val fresh = report.readText()
        report.setLastModified(System.currentTimeMillis() - 60000)
        JobProgress.report(5, 9, "bytes", "copying")
        val later = report.readText()
        report.setLastModified(System.currentTimeMillis() + 60000)
        JobProgress.report(9, 9, "bytes", "")
        val paced = "\"done\":3" in fresh && "\"text\":\"copying\"" in fresh && "\"done\":5" in later
        return mapOf("failed" to !paced)
    }
}
"#,
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Kotlin::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Kotlin::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_fresh_report_stays_until_it_is_old_or_the_work_is_done() {
    Kotlin::PACED.reports_to_the_named_file().await;
}
