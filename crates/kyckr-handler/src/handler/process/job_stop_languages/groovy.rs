use super::JobStopLanguages;

struct Groovy;

impl Groovy {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "groovy",
        programs: &[("java", "-version"), ("groovyc", "--version")],
        tells_its_id: r#"class Handler {
    static Object POST() {
        return [id: JobProgress.stopped() ? "stopped" : JobProgress.jobId()]
    }
}
"#,
        cleans_up: r#"class Handler {
    static Object POST() {
        String progress = System.getenv("KYCKR_JOB_PROGRESS")
        new File(progress + ".started").createNewFile()
        while (!JobProgress.stopped()) {
            Thread.sleep(20)
        }
        new File(progress + ".cleaned").createNewFile()
        return [cleaned: true]
    }
}
"#,
        fails: r#"class Handler {
    static Object POST() {
        throw new IllegalStateException("the disk is full")
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-203: a Groovy job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Groovy::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Groovy job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Groovy::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Groovy job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Groovy::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Groovy job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Groovy::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
