use super::JobStopLanguages;

struct Kotlin;

impl Kotlin {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "kt",
        programs: &[("java", "-version"), ("kotlinc", "-version")],
        tells_its_id: r#"object Handler {
    @JvmStatic fun POST(): Any? {
        return mapOf("id" to if (JobProgress.stopped()) "stopped" else JobProgress.jobId())
    }
}
"#,
        cleans_up: r#"object Handler {
    @JvmStatic fun POST(): Any? {
        val progress = System.getenv("KYCKR_JOB_PROGRESS")
        java.io.File(progress + ".started").createNewFile()
        while (!JobProgress.stopped()) {
            Thread.sleep(20)
        }
        java.io.File(progress + ".cleaned").createNewFile()
        return mapOf("cleaned" to true)
    }
}
"#,
        fails: r#"object Handler {
    @JvmStatic fun POST(): Any? {
        throw IllegalStateException("the disk is full")
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-203: a Kotlin job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Kotlin::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Kotlin job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Kotlin::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Kotlin job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Kotlin::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Kotlin job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Kotlin::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
