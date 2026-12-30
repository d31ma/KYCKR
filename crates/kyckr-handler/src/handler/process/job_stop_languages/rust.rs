use super::JobStopLanguages;

struct Rust;

impl Rust {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "rs",
        programs: &[("rustc", "--version")],
        tells_its_id: r#"struct Handler;
impl Handler {
    fn POST() -> Json {
        if JobProgress::stopped() {
            return Json::map([("id", String::from("stopped"))]);
        }
        Json::map([("id", JobProgress::job_id())])
    }
}
"#,
        cleans_up: r#"struct Handler;
impl Handler {
    fn POST() -> Json {
        let progress = std::env::var("KYCKR_JOB_PROGRESS").expect("progress");
        std::fs::write(format!("{progress}.started"), "").expect("started");
        while !JobProgress::stopped() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::fs::write(format!("{progress}.cleaned"), "").expect("cleaned");
        Json::map([("cleaned", true)])
    }
}
"#,
        fails: r#"struct DiskIsFull;
impl YonFailure for DiskIsFull {
    const MESSAGE: &'static str = "the disk is full";

    fn check_violations(&self) -> Vec<(&'static str, &'static str)> {
        Vec::new()
    }
}

struct Handler;
impl Handler {
    fn POST() -> Result<Json, DiskIsFull> {
        Err(DiskIsFull)
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-205: a Rust job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Rust::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-205: a Rust job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Rust::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-205: a Rust job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Rust::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-205: a Rust job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Rust::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
