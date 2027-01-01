#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

pub(crate) struct AsyncRoutes {
    files: [(&'static str, &'static str); 2],
}

impl AsyncRoutes {
    const PROGRAM: &'static str = "dotnet";
    const VERSION_FLAG: &'static str = "--version";
    const ITEM_PATH: &'static str = "/objects";
    const NOTHING_PATH: &'static str = "/objects/nothing";
    const VALUE_ITEM_PATH: &'static str = "/objects/value";
    const VALUE_NOTHING_PATH: &'static str = "/objects/value/nothing";
    const ITEM: &'static str = r#"{"name":"photos"}"#;

    const CSHARP: Self = Self {
        files: [
            (
                "server/models/Item.cs",
                r"public record Item(string Name);
",
            ),
            (
                "server/controllers/ObjectsController.cs",
                r#"using System.Threading.Tasks;
using Models;

[RequestRoute("/objects")]
[Public]
class ObjectsController
{
    [GetRoute]
    public async Task<Item> GetObject()
    {
        await Task.Yield();
        return new Item("photos");
    }

    [GetRoute("/nothing")]
    public async Task GetNothing()
    {
        await Task.Yield();
    }

    [GetRoute("/value")]
    public ValueTask<Item> GetValue()
    {
        return new ValueTask<Item>(GetObject());
    }

    [GetRoute("/value/nothing")]
    public async ValueTask GetNoValue()
    {
        await Task.Yield();
    }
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
                "server/controllers/ObjectsController.fs",
                r#"open System.Threading.Tasks
open Models

[<RequestRoute("/objects")>]
[<Public>]
type ObjectsController() =
    [<GetRoute>]
    member this.GetObject() : Task<Item> =
        task {
            do! Task.Yield()
            return { Name = "photos" }
        }

    [<GetRoute("/nothing")>]
    member this.GetNothing() : Task =
        task { do! Task.Yield() }

    [<GetRoute("/value")>]
    member this.GetValue() : ValueTask<Item> =
        ValueTask<Item>(this.GetObject())

    [<GetRoute("/value/nothing")>]
    member this.GetNoValue() : ValueTask =
        ValueTask(this.GetNothing())
"#,
            ),
        ],
    };

    async fn answer_after_they_wait(&self) {
        if !Self::available() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        Self::place(&self.files, root.path());
        let paths = [
            Self::ITEM_PATH,
            Self::NOTHING_PATH,
            Self::VALUE_ITEM_PATH,
            Self::VALUE_NOTHING_PATH,
        ];
        let answers = JsonHttp::get_all(root.path(), &paths).await;
        for answer in [&answers[0], &answers[2]] {
            Self::assert_answer(answer, "HTTP/1.1 200", Self::ITEM);
        }
        for answer in [&answers[1], &answers[3]] {
            Self::assert_answer(answer, "HTTP/1.1 204", "");
        }
    }

    pub(crate) fn available() -> bool {
        let answers = ProgramProbe::answers(Self::PROGRAM, Self::VERSION_FLAG);
        Toolchain::checked(Self::PROGRAM, answers)
    }

    pub(crate) fn place(files: &[(&str, &str)], root: &Path) {
        for (relative, source) in files {
            let file = root.join(relative);
            std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
            std::fs::write(file, source).expect("source");
        }
    }

    pub(crate) fn assert_answer(answer: &str, status_line: &str, expected: &str) {
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with(status_line), "{answer}");
        assert_eq!(body, expected, "{answer}");
    }
}

#[tokio::test]
async fn csharp_routes_answer_after_they_wait() {
    AsyncRoutes::CSHARP.answer_after_they_wait().await;
}

#[tokio::test]
async fn fsharp_routes_answer_after_they_wait() {
    AsyncRoutes::FSHARP.answer_after_they_wait().await;
}
