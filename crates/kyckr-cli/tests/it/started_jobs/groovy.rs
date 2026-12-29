use super::started_job_language::StartedJobLanguage;

pub(super) struct Groovy;

impl Groovy {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "groovy",
        program: ("groovyc", "--version"),
        model: (
            "server/models/Copy.groovy",
            r"record Copy(String title) {}
",
        ),
        worker: r#"import models.Copy

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
class Handler {
    @StartsJob("copy")
    static Copy POST() {
        new File('__RUNS__') << 'run\n'
        return __ANSWER__
    }
}
"#,
        copy: "new Copy('night copy')",
        nothing: "null",
        job: r#"import models.Copy

@Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
class Handler {
    static Map<String, Object> POST(Copy copied) {
        Thread.sleep(__SECONDS__ * 1000L)
        return [title: copied.title()]
    }
}
"#,
        fails: r#"@Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
class Handler {
    static Map<String, Object> POST() {
        throw new IllegalStateException('the source is away')
    }
}
"#,
        saves_error_text: false,
    };
}
