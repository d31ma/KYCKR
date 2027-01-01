#![allow(clippy::expect_used)]

use crate::async_routes::AsyncRoutes;
use crate::support::json_http::JsonHttp;

struct AsyncErrorMethods {
    files: [(&'static str, &'static str); 7],
}

impl AsyncErrorMethods {
    const PATHS: [&'static str; 4] = [
        "/objects/task",
        "/objects/value",
        "/objects/nothing",
        "/objects/plain",
    ];
    const ANSWERS: [(&'static str, &'static str); 4] = [
        ("HTTP/1.1 409", r#"{"name":"from a task"}"#),
        ("HTTP/1.1 410", r#"{"name":"from a value task"}"#),
        ("HTTP/1.1 423", "null"),
        ("HTTP/1.1 412", r#"{"name":"without a wait"}"#),
    ];

    const CSHARP: Self = Self {
        files: [
            (
                "server/models/Item.cs",
                r"public record Item(string Name);
",
            ),
            (
                "server/errors/DiskFull.cs",
                r#"class DiskFull : System.Exception {
    public DiskFull() : base("full") {}
}
"#,
            ),
            (
                "server/errors/DiskSlow.cs",
                r#"class DiskSlow : System.Exception {
    public DiskSlow() : base("slow") {}
}
"#,
            ),
            (
                "server/errors/DiskGone.cs",
                r#"class DiskGone : System.Exception {
    public DiskGone() : base("gone") {}
}
"#,
            ),
            (
                "server/errors/DiskBusy.cs",
                r#"class DiskBusy : System.Exception {
    public DiskBusy() : base("busy") {}
}
"#,
            ),
            (
                "server/controllers/DiskErrorHandler.cs",
                r#"using System.Threading.Tasks;
using Models;

[ErrorHandler]
class DiskErrorHandler
{
    [HandlesError]
    [ResponseStatus(409)]
    public async Task<Item> Full(DiskFull failure)
    {
        await Task.Yield();
        return new Item("from a task");
    }

    [HandlesError]
    [ResponseStatus(410)]
    public async ValueTask<Item> Slow(DiskSlow failure)
    {
        await Task.Yield();
        return new Item("from a value task");
    }

    [HandlesError]
    [ResponseStatus(423)]
    public async Task Gone(DiskGone failure)
    {
        await Task.Yield();
    }

    [HandlesError]
    [ResponseStatus(412)]
    public Item Busy(DiskBusy failure)
    {
        return new Item("without a wait");
    }
}
"#,
            ),
            (
                "server/controllers/ObjectsController.cs",
                r#"using Models;

[RequestRoute("/objects")]
[Public]
class ObjectsController
{
    [GetRoute("/task")]
    public Item GetTask() { throw new DiskFull(); }

    [GetRoute("/value")]
    public Item GetValue() { throw new DiskSlow(); }

    [GetRoute("/nothing")]
    public Item GetNothing() { throw new DiskGone(); }

    [GetRoute("/plain")]
    public Item GetPlain() { throw new DiskBusy(); }
}
"#,
            ),
        ],
    };

    const FSHARP: Self = Self {
        files: [
            (
                "server/models/Item.fs",
                r"type Item = { Name: string }
",
            ),
            (
                "server/errors/DiskFull.fs",
                r#"type DiskFull() =
    inherit System.Exception("full")
"#,
            ),
            (
                "server/errors/DiskSlow.fs",
                r#"type DiskSlow() =
    inherit System.Exception("slow")
"#,
            ),
            (
                "server/errors/DiskGone.fs",
                r#"type DiskGone() =
    inherit System.Exception("gone")
"#,
            ),
            (
                "server/errors/DiskBusy.fs",
                r#"type DiskBusy() =
    inherit System.Exception("busy")
"#,
            ),
            (
                "server/controllers/DiskErrorHandler.fs",
                r#"open System.Threading.Tasks
open Models

[<ErrorHandler>]
type DiskErrorHandler() =
    [<HandlesError>]
    [<ResponseStatus(409)>]
    member this.Full(failure: DiskFull) : Task<Item> =
        task {
            do! Task.Yield()
            return { Name = "from a task" }
        }

    [<HandlesError>]
    [<ResponseStatus(410)>]
    member this.Slow(failure: DiskSlow) : ValueTask<Item> =
        ValueTask<Item>(
            task {
                do! Task.Yield()
                return { Name = "from a value task" }
            }
        )

    [<HandlesError>]
    [<ResponseStatus(423)>]
    member this.Gone(failure: DiskGone) : Task =
        task { do! Task.Yield() }

    [<HandlesError>]
    [<ResponseStatus(412)>]
    member this.Busy(failure: DiskBusy) : Item = { Name = "without a wait" }
"#,
            ),
            (
                "server/controllers/ObjectsController.fs",
                r#"open Models

[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute("/task")>]
    member this.GetTask() : Item = raise (DiskFull())

    [<GetRoute("/value")>]
    member this.GetValue() : Item = raise (DiskSlow())

    [<GetRoute("/nothing")>]
    member this.GetNothing() : Item = raise (DiskGone())

    [<GetRoute("/plain")>]
    member this.GetPlain() : Item = raise (DiskBusy())
"#,
            ),
        ],
    };

    async fn answer_after_they_wait(&self) {
        if !AsyncRoutes::available() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        AsyncRoutes::place(&self.files, root.path());
        let answers = JsonHttp::get_all(root.path(), &Self::PATHS).await;
        assert_eq!(answers.len(), Self::ANSWERS.len());
        for (answer, (status_line, body)) in answers.iter().zip(Self::ANSWERS) {
            AsyncRoutes::assert_answer(answer, status_line, body);
        }
    }
}

#[tokio::test]
async fn csharp_error_methods_answer_after_they_wait() {
    AsyncErrorMethods::CSHARP.answer_after_they_wait().await;
}

#[tokio::test]
async fn fsharp_error_methods_answer_after_they_wait() {
    AsyncErrorMethods::FSHARP.answer_after_they_wait().await;
}
