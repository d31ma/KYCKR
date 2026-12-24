use super::JobProgressLanguages;

struct Python;

impl Python {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "py",
        programs: &[("python3", "--version")],
        worker: r#"class Handler:
    @staticmethod
    def POST(request):
        JobProgress.report(3, 9, "bytes", "copying")
        JobProgress.report(4, 9, "bytes", "copying")
        JobProgress.report(9, 9, "bytes", "")
        return {"failed": False}
"#,
    };

    const CHECKS_ITS_FILE: JobProgressLanguages = JobProgressLanguages {
        worker: r#"import json
import os
import time


class Handler:
    @staticmethod
    def written():
        with open(os.environ["KYCKR_JOB_PROGRESS"], encoding="utf-8") as file:
            return json.load(file)

    @staticmethod
    def POST(request):
        JobProgress.report(3, 9, "bytes", "copying")
        first = Handler.written()
        later = time.time() + 60
        os.utime(os.environ["KYCKR_JOB_PROGRESS"], (later, later))
        JobProgress.report(4, 9, "bytes", "copying")
        second = Handler.written()
        JobProgress.report(9, 9, "bytes", "")
        return {"failed": first["text"] != "copying" or second["done"] != 3}
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Python::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Python::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_keeps_its_note_and_one_that_comes_too_soon_is_not_written() {
    Python::CHECKS_ITS_FILE.reports_to_the_named_file().await;
}
