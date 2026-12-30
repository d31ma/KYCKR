use super::JobStopLanguages;

struct Ruby;

impl Ruby {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "rb",
        programs: &[("ruby", "--version")],
        tells_its_id: r#"class Handler
  def self.POST(request)
    { "id" => JobProgress.stopped() ? "stopped" : JobProgress.job_id() }
  end
end
"#,
        cleans_up: r##"class Handler
  def self.POST(request)
    progress = ENV.fetch("KYCKR_JOB_PROGRESS")
    File.write("#{progress}.started", "")
    sleep 0.02 until JobProgress.stopped()
    File.write("#{progress}.cleaned", "")
    {}
  end
end
"##,
        fails: r#"class Handler
  def self.POST(request)
    raise "the disk is full"
  end
end
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-201: a Ruby job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Ruby::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-201: a Ruby job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Ruby::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-201: a Ruby job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Ruby::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Ruby::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
