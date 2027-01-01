#![allow(clippy::expect_used)]

use super::{JobLanguage, JobWorker};

pub(super) struct RustWorker;

impl RustWorker {
    pub(super) const EXTENSION: &'static str = "rs";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.rs",
        r"pub struct Mirror {
    pub name: String,
}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.rs",
        r#"use crate::models::Mirror;

#[Job({"mostseconds":60})]
struct Handler {}
impl Handler {
    fn POST(mirror: Mirror) -> Json {
        if mirror.name != "photos" {
            panic!("the job input did not arrive");
        }
        Json::map([("name", mirror.name)])
    }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.rs",
        r#"use crate::models::Mirror;

#[Job({"mostseconds":60})]
struct Handler {}
impl Handler {
    fn POST(request: &http::Request<Vec<u8>>, mirror: Mirror) -> Json {
        if mirror.name != "photos" {
            panic!("the job input did not arrive");
        }
        Json::map([("name", mirror.name)])
    }
}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.rs",
        r#"#[Service]
struct MirrorNamesService {}
impl MirrorNamesService {
    fn new() -> Self {
        Self {}
    }

    fn expected(&self) -> String {
        String::from("photos")
    }
}
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.rs",
        r#"use crate::models::Mirror;

#[Job({"mostseconds":60})]
struct Handler {
    #[Needs]
    names: std::sync::Arc<MirrorNamesService>,
}
impl Handler {
    fn POST(&self, mirror: Mirror) -> Json {
        if mirror.name != self.names.expected() {
            panic!("the job input did not arrive");
        }
        Json::map([("name", mirror.name)])
    }
}
"#,
    );

    const MODEL_WITH_SIZE: (&'static str, &'static str) = (
        "server/models/Mirror.rs",
        r"pub struct Mirror {
    pub name: String,
    pub size: i64,
}
",
    );
    const REFUSED_INPUT: &'static str = "The job input does not fit: ";

    async fn proves(worker: (&'static str, &'static str)) {
        Self::runs([Self::MODEL, worker]).await;
    }

    async fn runs(files: [(&'static str, &'static str); 2]) {
        Self::with(files).runs_its_job().await;
    }

    fn with(files: [(&'static str, &'static str); 2]) -> JobWorker {
        JobWorker {
            extension: Self::EXTENSION,
            files,
        }
    }

    fn available() -> bool {
        [Self::EXTENSION, JobWorker::CONTROLLER]
            .into_iter()
            .all(|extension| JobLanguage::named(extension).available())
    }

    async fn failed_record(files: [(&'static str, &'static str); 2]) -> String {
        let failure = tokio::spawn(Self::runs(files))
            .await
            .expect_err("the job must not end as done");
        *failure
            .into_panic()
            .downcast::<String>()
            .expect("the record of the job")
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    RustWorker::proves(RustWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    RustWorker::proves(RustWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_job_whose_input_does_not_fit_the_model_fails_with_a_clear_text() {
    if !RustWorker::available() {
        return;
    }
    let files = [RustWorker::MODEL_WITH_SIZE, RustWorker::TAKES_MODEL];
    let record = RustWorker::failed_record(files).await;
    assert!(record.contains(RustWorker::REFUSED_INPUT), "{record}");
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    RustWorker::with([
        RustWorker::MODEL,
        RustWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE,
    ])
    .runs_its_job_with(RustWorker::SERVICE)
    .await;
}
