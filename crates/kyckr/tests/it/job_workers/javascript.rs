use super::JobWorker;

pub(super) struct JavascriptWorker;

impl JavascriptWorker {
    pub(super) const EXTENSION: &'static str = "js";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.js",
        r"/**
 * @typedef {Object} Mirror
 * @property {string} name
 */
export {}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.js",
        r#"@Job({"mostseconds":60})
export class Handler {
  /**
   * @param {Mirror} mirror
   * @returns {object}
   */
  static POST(mirror) {
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.js",
        r#"@Job({"mostseconds":60})
export class Handler {
  /**
   * @param {Request} request
   * @param {Mirror} mirror
   * @returns {object}
   */
  static POST(request, mirror) {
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
        "server/services/MirrorNamesService.js",
        r"@Service
export default class MirrorNamesService {
  /** @returns {string} */
  expected() {
    return 'photos'
  }
}
",
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.js",
        r#"@Job({"mostseconds":60})
export class Handler {
  /** @type {MirrorNamesService} */
  @Needs
  mirrorNamesService;

  /**
   * @param {Mirror} mirror
   * @returns {object}
   */
  POST(mirror) {
    if (mirror.name !== this.mirrorNamesService.expected()) {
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
    JavascriptWorker::proves(JavascriptWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    JavascriptWorker::proves(JavascriptWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    JavascriptWorker::with(JavascriptWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(JavascriptWorker::SERVICE)
        .await;
}
