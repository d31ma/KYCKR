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
#[ignore = "KYCKR-54: a JavaScript job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    JavascriptWorker::proves(JavascriptWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a JavaScript job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    JavascriptWorker::proves(JavascriptWorker::TAKES_REQUEST_AND_MODEL).await;
}
