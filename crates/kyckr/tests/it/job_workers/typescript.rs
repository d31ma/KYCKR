use super::JobWorker;

pub(super) struct TypescriptWorker;

impl TypescriptWorker {
    pub(super) const EXTENSION: &'static str = "ts";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.ts",
        r"export interface Mirror {
  name: string;
}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.ts",
        r#"import type { Mirror } from '/models/Mirror.ts';

@Job({"mostseconds":60})
export class Handler {
  static POST(mirror: Mirror): object {
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.ts",
        r#"import type { Mirror } from '/models/Mirror.ts';

@Job({"mostseconds":60})
export class Handler {
  static POST(request: Request, mirror: Mirror): object {
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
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
#[ignore = "KYCKR-54: a TypeScript job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    TypescriptWorker::proves(TypescriptWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a TypeScript job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    TypescriptWorker::proves(TypescriptWorker::TAKES_REQUEST_AND_MODEL).await;
}
