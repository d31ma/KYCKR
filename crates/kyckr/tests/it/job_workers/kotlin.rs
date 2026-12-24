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
#[ignore = "KYCKR-54: a Kotlin job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    KotlinWorker::proves(KotlinWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Kotlin job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    KotlinWorker::proves(KotlinWorker::TAKES_REQUEST_AND_MODEL).await;
}
