use super::JobStopLanguages;

struct Java;

impl Java {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "java",
        programs: &[("java", "-version"), ("javac", "-version")],
        tells_its_id: r#"class Handler {
    static Object POST() {
        return java.util.Map.of("id", JobProgress.stopped() ? "stopped" : JobProgress.jobId());
    }
}
"#,
        cleans_up: r#"import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

class Handler {
    static Object POST() throws Exception {
        String progress = System.getenv("KYCKR_JOB_PROGRESS");
        Files.createFile(Path.of(progress + ".started"));
        while (!JobProgress.stopped()) {
            Thread.sleep(20);
        }
        Files.createFile(Path.of(progress + ".cleaned"));
        return Map.of("cleaned", true);
    }
}
"#,
        fails: r#"class Handler {
    static Object POST() {
        throw new IllegalStateException("the disk is full");
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-203: a Java job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Java::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Java job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Java::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Java job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Java::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-203: a Java job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Java::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
