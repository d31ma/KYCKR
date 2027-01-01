#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::Path;

struct AsyncRoutes {
    files: [(&'static str, &'static str); 2],
}

impl AsyncRoutes {
    const PROGRAM: &'static str = "dotnet";
    const VERSION_FLAG: &'static str = "--version";
    const ITEM_PATH: &'static str = "/objects";
    const NOTHING_PATH: &'static str = "/objects/nothing";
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
        await Task.Delay(20);
        return new Item("photos");
    }

    [GetRoute("/nothing")]
    public async Task GetNothing()
    {
        await Task.Delay(20);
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
            do! Task.Delay(20)
            return { Name = "photos" }
        }

    [<GetRoute("/nothing")>]
    member this.GetNothing() : Task =
        task { do! Task.Delay(20) }
"#,
            ),
        ],
    };

    async fn answer_after_they_wait(&self) {
        if !Self::available() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        self.place(root.path());
        let paths = [Self::ITEM_PATH, Self::NOTHING_PATH];
        let answers = JsonHttp::get_all(root.path(), &paths).await;
        Self::assert_answer(&answers[0], "HTTP/1.1 200", Self::ITEM);
        Self::assert_answer(&answers[1], "HTTP/1.1 204", "");
    }

    fn available() -> bool {
        let answers = ProgramProbe::answers(Self::PROGRAM, Self::VERSION_FLAG);
        Toolchain::checked(Self::PROGRAM, answers)
    }

    fn place(&self, root: &Path) {
        for (relative, source) in self.files {
            let file = root.join(relative);
            std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
            std::fs::write(file, source).expect("source");
        }
    }

    fn assert_answer(answer: &str, status_line: &str, expected: &str) {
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
