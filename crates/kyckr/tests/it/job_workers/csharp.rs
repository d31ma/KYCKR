use super::JobWorker;

pub(super) struct CsharpWorker;

impl CsharpWorker {
    pub(super) const EXTENSION: &'static str = "cs";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.cs",
        r"public record Mirror(string Name);
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.cs",
        r#"using Models;

[Job({"mostseconds":60})]
sealed class Handler
{
    public static object POST(Mirror mirror)
    {
        if (mirror.Name != "photos")
        {
            throw new System.InvalidOperationException("the job input did not arrive");
        }
        return new { name = mirror.Name };
    }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.cs",
        r#"using System.Net.Http;
using Models;

[Job({"mostseconds":60})]
sealed class Handler
{
    public static object POST(HttpRequestMessage request, Mirror mirror)
    {
        if (mirror.Name != "photos")
        {
            throw new System.InvalidOperationException("the job input did not arrive");
        }
        return new { name = mirror.Name };
    }
}
"#,
    );
    const TWO_POSTS: (&'static str, &'static str) = (
        "server/workers/mirror.cs",
        r#"using System.Net.Http;
using Models;

[Job({"mostseconds":60})]
sealed class Handler
{
    public static object POST(Mirror mirror)
    {
        if (mirror.Name != "photos")
        {
            throw new System.InvalidOperationException("the job input did not arrive");
        }
        return new { name = mirror.Name };
    }

    public static object POST(HttpRequestMessage request)
    {
        throw new System.InvalidOperationException("the second POST ran");
    }
}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.cs",
        r#"[Service]
class MirrorNamesService
{
    public string Expected() { return "photos"; }
}
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.cs",
        r#"using Models;

[Job({"mostseconds":60})]
sealed class Handler
{
    [Needs]
    MirrorNamesService _names;

    public object POST(Mirror mirror)
    {
        if (mirror.Name != _names.Expected())
        {
            throw new System.InvalidOperationException("the job input did not arrive");
        }
        return new { name = mirror.Name };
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
    CsharpWorker::proves(CsharpWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    CsharpWorker::proves(CsharpWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_with_two_posts_runs_the_first_one() {
    CsharpWorker::proves(CsharpWorker::TWO_POSTS).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    CsharpWorker::with(CsharpWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(CsharpWorker::SERVICE)
        .await;
}
