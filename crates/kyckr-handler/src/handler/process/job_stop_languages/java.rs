use super::{JobProgressLanguages, JobStopLanguages};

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
    const KEEPS_A_THREAD: JobStopLanguages = JobStopLanguages {
        fails: r#"class Handler {
    static Object POST() {
        new Thread(Handler::rest).start();
        throw new IllegalStateException("the disk is full");
    }

    static void rest() {
        try {
            Thread.sleep(600000);
        } catch (InterruptedException woken) {
            Thread.currentThread().interrupt();
        }
    }
}
"#,
        ..Java::LANGUAGE
    };
    const OPERATION: &'static str = "worker.run";
    const TAKES_THE_REQUEST: &'static str = r#"class Handler {
    static Object POST(__YonFrame request) {
        return request.arguments().get(0);
    }
}
"#;
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Java::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Java::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Java::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Java::LANGUAGE.a_failed_job_shows_its_error_text().await;
}

#[tokio::test]
async fn a_failed_job_ends_while_its_own_thread_still_runs() {
    Java::KEEPS_A_THREAD
        .a_failed_job_shows_its_error_text()
        .await;
}

#[tokio::test]
async fn a_job_that_takes_only_the_request_gets_its_input() {
    if !Java::LANGUAGE.available() {
        Java::LANGUAGE.say_skipped();
        return;
    }
    let input = serde_json::json!({"title": "night copy"});
    let root = tempfile::tempdir().expect("project");
    let source =
        JobProgressLanguages::source(&root, Java::LANGUAGE.extension, Java::TAKES_THE_REQUEST);
    let mut request = JobProgressLanguages::request("");
    request.operation = String::from(Java::OPERATION);
    request.arguments = Some(vec![input.clone()]);
    let supervisor = JobProgressLanguages::supervisor(JobStopLanguages::PLACES);
    let outcome = JobStopLanguages::job()
        .run(&supervisor, &source, &request)
        .await;
    assert_eq!(
        JobProgressLanguages::finished_body(&outcome),
        input,
        "{outcome:?}"
    );
}
