use super::JobWorker;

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
    fn POST(_request: &http::Request<Vec<u8>>, mirror: Mirror) -> Json {
        if mirror.name != "photos" {
            panic!("the job input did not arrive");
        }
        Json::map([("name", mirror.name)])
    }
}
"#,
    );

    async fn proves(worker: (&'static str, &'static str)) {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
        .runs_its_job()
        .await;
    }
}

#[tokio::test]
#[ignore = "KYCKR-54: a Rust job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    RustWorker::proves(RustWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Rust job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    RustWorker::proves(RustWorker::TAKES_REQUEST_AND_MODEL).await;
}
