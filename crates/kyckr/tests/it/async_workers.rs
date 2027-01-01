#![allow(clippy::expect_used)]

use crate::worker_needs::NeedingWorker;

struct AsyncWorker {
    language: NeedingWorker,
    files: [(&'static str, &'static str); 3],
}

impl AsyncWorker {
    const HEARD_MARK: &'static str = "__HEARD__";
    const HEARD: &'static str = "heard.txt";
    const EVENTS: &'static str = "before\nafter\n";
    const WORKER: usize = 2;

    const CSHARP: Self = Self {
        language: NeedingWorker::CSHARP,
        files: [
            (
                "server/models/Mirror.cs",
                r"public record Mirror(string Name);
",
            ),
            (
                "server/services/MirrorNamesService.cs",
                r#"using Models;

[Service]
class MirrorNamesService
{
    [OnEvent]
    public void Keep(Mirror mirror)
    {
        System.IO.File.AppendAllText("__HEARD__", mirror.Name + "\n");
    }
}
"#,
            ),
            (
                "server/workers/mirror.cs",
                r#"using System.Threading.Tasks;
using Models;

[Job({"mostseconds":60})]
class Handler
{
    [Needs]
    MirrorNamesService _names;

    [Needs]
    ApplicationEventPublisher _publisher;

    public async Task<int> POST()
    {
        _publisher.PublishEvent(new Mirror("before"));
        await Task.Delay(50);
        _publisher.PublishEvent(new Mirror("after"));
        return 42;
    }
}
"#,
            ),
        ],
    };

    const FSHARP: Self = Self {
        language: NeedingWorker::FSHARP,
        files: [
            (
                "server/models/Mirror.fs",
                r"type Mirror = { Name: string }
",
            ),
            (
                "server/services/MirrorNamesService.fs",
                r#"open Models

[<Service>]
type MirrorNamesService() =
    [<OnEvent>]
    member this.Keep(mirror: Mirror) : unit =
        System.IO.File.AppendAllText("__HEARD__", mirror.Name + "\n")
"#,
            ),
            (
                "server/workers/mirror.fs",
                r#"open System.Threading.Tasks
open Models

[<Job({"mostseconds":60})>]
type Handler(names: MirrorNamesService, publisher: ApplicationEventPublisher) =
    member this.POST() : Task<int> =
        publisher.PublishEvent({ Name = "before" }) |> ignore
        task {
            do! Task.Delay(50)
            publisher.PublishEvent({ Name = "after" }) |> ignore
            return 42
        }
"#,
            ),
        ],
    };

    async fn sends_every_event(&self) {
        if self.language.skipped() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        let heard = root.path().join(Self::HEARD);
        let heard_path = heard.to_string_lossy();
        for (relative, source) in self.files {
            let file = root.path().join(relative);
            std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
            std::fs::write(file, source.replace(Self::HEARD_MARK, &heard_path)).expect("source");
        }
        let (worker, _) = self.files[Self::WORKER];
        let answer = self.language.invoke(root.path(), worker).await;
        assert_eq!(answer.trim(), NeedingWorker::ANSWER, "{worker}");
        let events = std::fs::read_to_string(heard).expect("heard events");
        assert_eq!(events, Self::EVENTS, "{worker}");
    }
}

#[tokio::test]
async fn a_csharp_worker_that_waits_sends_the_events_from_after_its_wait() {
    AsyncWorker::CSHARP.sends_every_event().await;
}

#[tokio::test]
async fn an_fsharp_worker_that_waits_sends_the_events_from_after_its_wait() {
    AsyncWorker::FSHARP.sends_every_event().await;
}
