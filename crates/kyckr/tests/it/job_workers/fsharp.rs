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
    const TWO_POSTS: (&'static str, &'static str) = (
        "server/workers/mirror.fs",
        r#"open System.Net.Http
open Models

[<Job({"mostseconds":60})>]
type Handler() =
    static member POST(mirror: Mirror) : obj =
        if mirror.Name <> "photos" then failwith "the job input did not arrive"
        box {| name = mirror.Name |}

    static member POST(request: HttpRequestMessage) : obj =
        failwith "the second POST ran"
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.fs",
        r#"[<Service>]
type MirrorNamesService() =
    member this.Expected() : string = "photos"
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.fs",
        r#"open Models

[<Job({"mostseconds":60})>]
type Handler(names: MirrorNamesService) =
    member this.POST(mirror: Mirror) : obj =
        if mirror.Name <> names.Expected() then failwith "the job input did not arrive"
        box {| name = mirror.Name |}
"#,
    );

    fn with(worker: (&'static str, &'static str)) -> JobWorker {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
    }

    async fn proves(worker: (&'static str, &'static str)) {
        Self::with(worker).runs_its_job().await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    FsharpWorker::proves(FsharpWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    FsharpWorker::proves(FsharpWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_with_two_posts_runs_the_first_one() {
    FsharpWorker::proves(FsharpWorker::TWO_POSTS).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    FsharpWorker::with(FsharpWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(FsharpWorker::SERVICE)
        .await;
}
