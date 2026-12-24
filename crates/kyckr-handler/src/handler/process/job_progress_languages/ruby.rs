use super::JobProgressLanguages;

struct Ruby;

impl Ruby {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "rb",
        programs: &[("ruby", "--version")],
        worker: r#"class Handler
  def self.POST(request)
    JobProgress.report(3, 9, "bytes", "copying")
    JobProgress.report(4, 9, "bytes", "copying")
    JobProgress.report(9, 9, "bytes", "")
    { "failed" => false }
  end
end
"#,
    };

    const CHECKS_ITS_FILE: JobProgressLanguages = JobProgressLanguages {
        worker: r#"require "json"

class Handler
  def self.written
    JSON.parse(File.read(ENV.fetch("KYCKR_JOB_PROGRESS")))
  end

  def self.POST(request)
    JobProgress.report(3, 9, "bytes", "copying")
    first = written
    later = Time.now + 60
    File.utime(later, later, ENV.fetch("KYCKR_JOB_PROGRESS"))
    JobProgress.report(4, 9, "bytes", "copying")
    second = written
    JobProgress.report(9, 9, "bytes", "")
    { "failed" => first["text"] != "copying" || second["done"] != 3 }
  end
end
"#,
        ..Self::LANGUAGE
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Ruby::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Ruby::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_keeps_its_note_and_one_that_comes_too_soon_is_not_written() {
    Ruby::CHECKS_ITS_FILE.reports_to_the_named_file().await;
}
