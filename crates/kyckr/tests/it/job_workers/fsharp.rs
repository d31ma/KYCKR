use super::JobWorker;

pub(super) struct FsharpWorker;

impl FsharpWorker {
    pub(super) const EXTENSION: &'static str = "fs";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.fs",
        r"type Mirror = { Name: string }
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.fs",
        r#"open Models

[<Job({"mostseconds":60})>]
type Handler() =
    static member POST(mirror: Mirror) : obj =
        if mirror.Name <> "photos" then failwith "the job input did not arrive"
        box {| name = mirror.Name |}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.fs",
        r#"open System.Net.Http
open Models

[<Job({"mostseconds":60})>]
type Handler() =
    static member POST(request: HttpRequestMessage, mirror: Mirror) : obj =
        if mirror.Name <> "photos" then failwith "the job input did not arrive"
        box {| name = mirror.Name |}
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
#[ignore = "KYCKR-54: an F# job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    FsharpWorker::proves(FsharpWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: an F# job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    FsharpWorker::proves(FsharpWorker::TAKES_REQUEST_AND_MODEL).await;
}
