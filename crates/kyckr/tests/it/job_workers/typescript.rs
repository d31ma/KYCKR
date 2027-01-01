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
    if (request.method !== 'POST') {
      throw new Error('the request did not arrive')
    }
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.ts",
        r"@Service
export default class MirrorNamesService {
  expected(): string {
    return 'photos'
  }
}
",
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.ts",
        r#"import type { Mirror } from '/models/Mirror.ts';

@Job({"mostseconds":60})
export class Handler {
  @Needs
  names!: MirrorNamesService;

  POST(mirror: Mirror): object {
    if (mirror.name !== this.names.expected()) {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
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
    TypescriptWorker::proves(TypescriptWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    TypescriptWorker::proves(TypescriptWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    TypescriptWorker::with(TypescriptWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(TypescriptWorker::SERVICE)
        .await;
}
