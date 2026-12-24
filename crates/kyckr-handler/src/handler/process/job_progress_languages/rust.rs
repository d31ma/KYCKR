use super::JobProgressLanguages;
use std::fs;
use std::time::{Duration, SystemTime};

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
    const UNFINISHED: JobProgressLanguages = JobProgressLanguages {
        worker: r#"struct Handler;
impl Handler {
    fn POST() -> Json {
        let report = JobProgress::report(3, 9, "bytes", "copying \"photos\"");
        Json::map([("failed", report.is_err())])
    }
}
"#,
        ..Self::LANGUAGE
    };
    const EARLIER_REPORT: &'static str = "an earlier report";
    const AN_HOUR: Duration = Duration::from_hours(1);

    async fn unfinished_report_over(earlier: SystemTime) -> String {
        let root = tempfile::tempdir().expect("project");
        let progress = root.path().join(JobProgressLanguages::PROGRESS_FILE);
        fs::write(&progress, Self::EARLIER_REPORT).expect("earlier report");
        fs::File::options()
            .write(true)
            .open(&progress)
            .and_then(|file| file.set_modified(earlier))
            .expect("time of the earlier report");
        let job = JobProgressLanguages::job().with_progress_file(progress.clone());
        Self::UNFINISHED.finishes(&root, &job).await;
        fs::read_to_string(&progress).expect("progress file")
    }
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Rust::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Rust::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn an_unfinished_report_replaces_an_old_one_and_keeps_its_note() {
    if !Rust::LANGUAGE.available() {
        Rust::LANGUAGE.say_skipped();
        return;
    }
    let written = Rust::unfinished_report_over(SystemTime::now() - Rust::AN_HOUR).await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&written).expect("progress JSON"),
        serde_json::json!({
            "done": 3, "total": 9, "unit": "bytes", "text": "copying \"photos\""
        })
    );
}

#[tokio::test]
async fn an_unfinished_report_does_not_replace_a_fresh_one() {
    if !Rust::LANGUAGE.available() {
        Rust::LANGUAGE.say_skipped();
        return;
    }
    let written = Rust::unfinished_report_over(SystemTime::now() + Rust::AN_HOUR).await;
    assert_eq!(written, Rust::EARLIER_REPORT);
}
