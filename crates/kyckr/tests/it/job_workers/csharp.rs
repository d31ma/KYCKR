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
#[ignore = "KYCKR-54: a C# job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    CsharpWorker::proves(CsharpWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a C# job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    CsharpWorker::proves(CsharpWorker::TAKES_REQUEST_AND_MODEL).await;
}
