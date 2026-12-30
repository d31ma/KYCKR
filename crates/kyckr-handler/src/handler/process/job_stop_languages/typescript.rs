use super::JobStopLanguages;

struct Typescript;

impl Typescript {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "ts",
        programs: &[("node", "--version")],
        tells_its_id: r#"export class Handler {
  static POST(): { id: string } {
    return { id: JobProgress.stopped() ? "stopped" : JobProgress.jobId() }
  }
}
"#,
        cleans_up: r#"import fs from "node:fs"

export class Handler {
  static async POST(): Promise<object> {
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
  static POST(): object {
    throw new Error("the disk is full")
  }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-200: a TypeScript job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Typescript::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-200: a TypeScript job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Typescript::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-200: a TypeScript job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Typescript::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Typescript::LANGUAGE
        .a_failed_job_shows_its_error_text()
        .await;
}
