use super::JobStopLanguages;

struct Javascript;

impl Javascript {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "js",
        programs: &[("node", "--version")],
        tells_its_id: r#"export class Handler {
  static POST() {
    return { id: JobProgress.stopped() ? "stopped" : JobProgress.jobId() }
  }
}
"#,
        cleans_up: r#"import fs from "node:fs"

export class Handler {
  static async POST() {
    const progress = process.env.KYCKR_JOB_PROGRESS
    fs.writeFileSync(`${progress}.started`, "")
    while (!JobProgress.stopped()) {
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    fs.writeFileSync(`${progress}.cleaned`, "")
    return {}
  }
}
"#,
        fails: r#"export class Handler {
  static POST() {
    throw new Error("the disk is full")
  }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-200: a JavaScript job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Javascript::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-200: a JavaScript job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Javascript::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-200: a JavaScript job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Javascript::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Javascript::LANGUAGE
        .a_failed_job_shows_its_error_text()
        .await;
}
