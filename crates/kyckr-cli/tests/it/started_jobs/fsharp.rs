use super::started_job_language::StartedJobLanguage;

pub(super) struct Fsharp;

impl Fsharp {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "fs",
        program: ("dotnet", "--version"),
        model: (
            "server/models/Copy.fs",
            r#"open System.Text.Json.Serialization

type Copy = { [<JsonPropertyName("title")>] Title: string }
"#,
        ),
        worker: r#"open Models

[<Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})>]
type Handler() =
    [<StartsJob("copy")>]
    static member POST() : Copy option =
        System.IO.File.AppendAllText("__RUNS__", "run\n")
        __ANSWER__
"#,
        copy: "Some { Title = \"night copy\" }",
        nothing: "None",
        job: r#"open Models

[<Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})>]
type Handler() =
    static member POST(copied: Copy) : obj =
        System.Threading.Thread.Sleep(__SECONDS__ * 1000)
        box {| title = copied.Title |}
"#,
        fails: r#"[<Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})>]
type Handler() =
    static member POST() : obj =
        failwith "the source is away"
"#,
        saves_error_text: false,
    };
    pub(super) const RETURNS_PLAIN_MODEL: StartedJobLanguage = StartedJobLanguage {
        model: (
            "server/models/Copy.fs",
            r"type Copy = { Title: string }
",
        ),
        ..Self::LANGUAGE
    };
}
