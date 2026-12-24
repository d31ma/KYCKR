use super::JobProgressLanguages;
use std::fs;
use std::time::SystemTime;

impl JobProgressLanguages {
    const EARLIER_REPORT: &'static str = r#"{"done":1,"total":9,"unit":"bytes"}"#;

    pub(super) async fn keeps_the_note(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let root = tempfile::tempdir().expect("project");
        let progress = root.path().join(Self::PROGRESS_FILE);
        let job = Self::job().with_progress_file(progress.clone());
        self.finishes(&root, &job).await;
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&progress).expect("progress file"))
                .expect("progress JSON");
        assert_eq!(
            written,
            serde_json::json!({"done": 3, "total": 9, "unit": "bytes", "text": "copying"})
        );
    }

    pub(super) async fn skips_a_report_that_comes_too_soon(&self) {
        if !self.available() {
            self.say_skipped();
            return;
        }
        let root = tempfile::tempdir().expect("project");
        let progress = root.path().join(Self::PROGRESS_FILE);
        fs::write(&progress, Self::EARLIER_REPORT).expect("earlier report");
        fs::File::options()
            .write(true)
            .open(&progress)
            .expect("progress file")
            .set_modified(SystemTime::now() + Self::LONGEST)
            .expect("time of the earlier report");
        let job = Self::job().with_progress_file(progress.clone());
        self.finishes(&root, &job).await;
        assert_eq!(
            fs::read_to_string(&progress).expect("progress file"),
            Self::EARLIER_REPORT
        );
    }
}

struct Javascript;

impl Javascript {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "js",
        programs: &[("node", "--version")],
        worker: r#"export class Handler {
  static POST() {
    JobProgress.report(3, 9, "bytes", "copying")
    JobProgress.report(4, 9, "bytes", "copying")
    JobProgress.report(9, 9, "bytes", "")
    return { failed: false }
  }
}
"#,
    };

    const ONE_REPORT: JobProgressLanguages = JobProgressLanguages {
        worker: r#"export class Handler {
  static POST() {
    JobProgress.report(3, 9, "bytes", "copying")
    return { failed: false }
  }
}
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Javascript::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Javascript::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_keeps_its_note() {
    Javascript::ONE_REPORT.keeps_the_note().await;
}

#[tokio::test]
async fn a_report_soon_after_another_is_not_written() {
    Javascript::ONE_REPORT
        .skips_a_report_that_comes_too_soon()
        .await;
}
