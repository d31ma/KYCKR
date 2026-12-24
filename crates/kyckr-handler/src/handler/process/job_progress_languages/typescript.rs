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
}

#[tokio::test]
#[ignore = "KYCKR-56: typescript has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Typescript::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: typescript has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Typescript::LANGUAGE.does_nothing_outside_a_job().await;
}
