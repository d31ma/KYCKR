use super::started_job_language::StartedJobLanguage;

pub(super) struct Csharp;

impl Csharp {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "cs",
        program: ("dotnet", "--version"),
        model: (
            "server/models/Copy.cs",
            r#"using System.Text.Json.Serialization;

public record Copy([property: JsonPropertyName("title")] string Title);
"#,
        ),
        worker: r#"using Models;

[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
public static class Handler
{
    [StartsJob("copy")]
    public static Copy? POST()
    {
        System.IO.File.AppendAllText("__RUNS__", "run\n");
        return __ANSWER__;
    }
}
"#,
        copy: "new Copy(\"night copy\")",
        nothing: "null",
        job: r#"using Models;

[Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})]
public static class Handler
{
    public static object POST(Copy copied)
    {
        System.Threading.Thread.Sleep(__SECONDS__ * 1000);
        return new { title = copied.Title };
    }
}
"#,
        fails: r#"[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]
public static class Handler
{
    public static object POST()
    {
        throw new System.InvalidOperationException("the source is away");
    }
}
"#,
        saves_error_text: false,
    };
    pub(super) const RETURNS_PLAIN_MODEL: StartedJobLanguage = StartedJobLanguage {
        model: (
            "server/models/Copy.cs",
            r"public record Copy(string Title);
",
        ),
        ..Self::LANGUAGE
    };
}
