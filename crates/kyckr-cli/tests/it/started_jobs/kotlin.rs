use super::started_job_language::StartedJobLanguage;

pub(super) struct Kotlin;

impl Kotlin {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "kt",
        program: ("kotlinc", "-version"),
        model: (
            "server/models/Copy.kt",
            r"data class Copy(val title: String)
",
        ),
        worker: r#"import java.io.File
import models.Copy

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
object Handler {
    @StartsJob("copy")
    fun POST(): Copy? {
        File("__RUNS__").appendText("run\n")
        return __ANSWER__
    }
}
"#,
        copy: "Copy(\"night copy\")",
        nothing: "null",
        job: r#"import models.Copy

@Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
object Handler {
    fun POST(copied: Copy): Map<String, Any?> {
        Thread.sleep(__SECONDS__ * 1000L)
        return mapOf("title" to copied.title)
    }
}
"#,
        fails: r#"@Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
object Handler {
    fun POST(): Map<String, Any?> {
        throw IllegalStateException("the source is away")
    }
}
"#,
        saves_error_text: false,
    };
}
