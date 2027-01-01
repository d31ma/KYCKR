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
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.groovy",
        r"@Service
class MirrorNamesService {
    String expected() {
        return 'photos'
    }
}
",
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.groovy",
        r#"import models.Mirror

@Job({"mostseconds":60})
class Handler {
    @Needs
    MirrorNamesService names

    Map<String, Object> POST(Mirror mirror) {
        if (mirror.name() != names.expected()) {
            throw new IllegalStateException('the job input did not arrive')
        }
        return [name: mirror.name()]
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
    GroovyWorker::proves(GroovyWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    GroovyWorker::proves(GroovyWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    GroovyWorker::with(GroovyWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(GroovyWorker::SERVICE)
        .await;
}
