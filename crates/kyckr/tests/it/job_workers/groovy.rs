use super::JobWorker;

pub(super) struct GroovyWorker;

impl GroovyWorker {
    pub(super) const EXTENSION: &'static str = "groovy";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.groovy",
        r"record Mirror(String name) {}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.groovy",
        r#"import models.Mirror

@Job({"mostseconds":60})
class Handler {
    static Map<String, Object> POST(Mirror mirror) {
        if (mirror.name() != 'photos') {
            throw new IllegalStateException('the job input did not arrive')
        }
        return [name: mirror.name()]
    }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.groovy",
        r#"import com.sun.net.httpserver.HttpExchange
import models.Mirror

@Job({"mostseconds":60})
class Handler {
    static Map<String, Object> POST(HttpExchange request, Mirror mirror) {
        if (mirror.name() != 'photos') {
            throw new IllegalStateException('the job input did not arrive')
        }
        return [name: mirror.name()]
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
#[ignore = "KYCKR-54: a Groovy job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    GroovyWorker::proves(GroovyWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Groovy job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    GroovyWorker::proves(GroovyWorker::TAKES_REQUEST_AND_MODEL).await;
}
