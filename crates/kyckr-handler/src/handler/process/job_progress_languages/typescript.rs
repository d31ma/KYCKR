use super::JobProgressLanguages;

struct Typescript;

impl Typescript {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "ts",
        programs: &[("node", "--version")],
        worker: r#"export class Handler {
  static POST(): { failed: boolean } {
    JobProgress.report(3, 9, "bytes", "copying")
    JobProgress.report(4, 9, "bytes", "copying")
    JobProgress.report(9, 9, "bytes", "")
    return { failed: false }
  }
}
"#,
    };

    const CHECKS_ITS_FILE: JobProgressLanguages = JobProgressLanguages {
        worker: r#"import fs from "node:fs"

export class Handler {
  static written(): { done: number; text?: string } {
    return JSON.parse(fs.readFileSync(process.env.KYCKR_JOB_PROGRESS, "utf8"))
  }

  static POST(): { failed: boolean } {
    JobProgress.report(3, 9, "bytes", "copying")
    const first = Handler.written()
    const later = new Date(Date.now() + 60000)
    fs.utimesSync(process.env.KYCKR_JOB_PROGRESS, later, later)
    JobProgress.report(4, 9, "bytes", "copying")
    const second = Handler.written()
    JobProgress.report(9, 9, "bytes", "")
    return { failed: first.text !== "copying" || second.done !== 3 }
  }
}
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Typescript::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Typescript::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_keeps_its_note_and_one_that_comes_too_soon_is_not_written() {
    Typescript::CHECKS_ITS_FILE
        .reports_to_the_named_file()
        .await;
}
