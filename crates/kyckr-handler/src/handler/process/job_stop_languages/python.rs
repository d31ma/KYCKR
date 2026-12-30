use super::JobStopLanguages;

struct Python;

impl Python {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "py",
        programs: &[("python3", "--version")],
        tells_its_id: r#"class Handler:
    @staticmethod
    def POST(request):
        return {"id": "stopped" if JobProgress.stopped() else JobProgress.job_id()}
"#,
        cleans_up: r#"import os
import time


class Handler:
    @staticmethod
    def POST(request):
        progress = os.environ["KYCKR_JOB_PROGRESS"]
        open(progress + ".started", "w").close()
        while not JobProgress.stopped():
            time.sleep(0.02)
        open(progress + ".cleaned", "w").close()
        return {}
"#,
        fails: r#"class Handler:
    @staticmethod
    def POST(request):
        raise RuntimeError("the disk is full")
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-201: a Python job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Python::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-201: a Python job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Python::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-201: a Python job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Python::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Python::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
