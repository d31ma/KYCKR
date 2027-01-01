use super::JobWorker;

pub(super) struct PythonWorker;

impl PythonWorker {
    pub(super) const EXTENSION: &'static str = "py";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.py",
        r"from dataclasses import dataclass


@dataclass
class Mirror:
    name: str
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.py",
        r#"from models import Mirror


@job({"mostseconds":60})
class Handler:
    @staticmethod
    def POST(mirror: Mirror):
        if mirror.name != "photos":
            raise ValueError("the job input did not arrive")
        return {"name": mirror.name}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.py",
        r#"from models import Mirror


@job({"mostseconds":60})
class Handler:
    @staticmethod
    def POST(request, mirror: Mirror):
        if mirror.name != "photos":
            raise ValueError("the job input did not arrive")
        return {"name": mirror.name}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.py",
        r#"@service
class MirrorNamesService:
    def expected(self) -> str:
        return "photos"
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.py",
        r#"from typing import Annotated

from models import Mirror


@job({"mostseconds":60})
class Handler:
    names: Annotated[MirrorNamesService, needs]

    def POST(self, mirror: Mirror):
        if mirror.name != self.names.expected():
            raise ValueError("the job input did not arrive")
        return {"name": mirror.name}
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
    PythonWorker::proves(PythonWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    PythonWorker::proves(PythonWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    PythonWorker::with(PythonWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(PythonWorker::SERVICE)
        .await;
}
