use super::JobProgressLanguages;

struct Rust;

impl Rust {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "rs",
        programs: &[("rustc", "--version")],
        worker: r#"struct Handler;
impl Handler {
    fn POST() -> Json {
        let reports: [std::io::Result<()>; 3] = [
            JobProgress::report(3, 9, "bytes", "copying"),
            JobProgress::report(4, 9, "bytes", "copying"),
            JobProgress::report(9, 9, "bytes", ""),
        ];
        Json::map([("failed", reports.iter().any(Result::is_err))])
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: rust has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Rust::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: rust has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Rust::LANGUAGE.does_nothing_outside_a_job().await;
}
