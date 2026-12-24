use super::JobWorker;

pub(super) struct KotlinWorker;

impl KotlinWorker {
    pub(super) const EXTENSION: &'static str = "kt";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.kt",
        r"data class Mirror(val name: String)
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.kt",
        r#"import models.Mirror

@Job({"mostseconds":60})
object Handler {
    @JvmStatic
    fun POST(mirror: Mirror): Map<String, Any?> {
        if (mirror.name != "photos") {
            throw IllegalStateException("the job input did not arrive")
        }
        return mapOf("name" to mirror.name)
    }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.kt",
        r#"import com.sun.net.httpserver.HttpExchange
import models.Mirror

@Job({"mostseconds":60})
object Handler {
    @JvmStatic
    fun POST(request: HttpExchange, mirror: Mirror): Map<String, Any?> {
        if (mirror.name != "photos") {
            throw IllegalStateException("the job input did not arrive")
        }
        return mapOf("name" to mirror.name)
    }
}
"#,
    );
    const HAS_TWO_POST_METHODS: (&'static str, &'static str) = (
        "server/workers/mirror.kt",
        r#"import com.sun.net.httpserver.HttpExchange
import models.Mirror

@Job({"mostseconds":60})
object Handler {
    @JvmStatic
    fun POST(mirror: Mirror): Map<String, Any?> {
        return mapOf("name" to mirror.name)
    }

    @JvmStatic
    fun POST(request: HttpExchange): Map<String, Any?> {
        throw IllegalStateException("the method without the model ran")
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
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    KotlinWorker::proves(KotlinWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    KotlinWorker::proves(KotlinWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_with_two_post_methods_runs_the_one_with_the_model() {
    KotlinWorker::proves(KotlinWorker::HAS_TWO_POST_METHODS).await;
}
