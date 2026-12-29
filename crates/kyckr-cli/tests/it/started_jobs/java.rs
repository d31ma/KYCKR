use super::started_job_language::StartedJobLanguage;

pub(super) struct Java;

impl Java {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "java",
        program: ("javac", "-version"),
        model: (
            "server/models/Copy.java",
            r"record Copy(String title) {}
",
        ),
        worker: r#"import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import models.Copy;

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
class Handler {
    @StartsJob("copy")
    static Copy POST() throws IOException {
        Files.writeString(Path.of("__RUNS__"), "run\n", StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        return __ANSWER__;
    }
}
"#,
        copy: "new Copy(\"night copy\")",
        nothing: "null",
        job: r#"import java.util.Map;
import models.Copy;

@Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
class Handler {
    static Map<String, Object> POST(Copy copied) throws InterruptedException {
        Thread.sleep(__SECONDS__ * 1000L);
        return Map.of("title", copied.title());
    }
}
"#,
        fails: r#"import java.util.Map;

@Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
class Handler {
    static Map<String, Object> POST() {
        throw new IllegalStateException("the source is away");
    }
}
"#,
        saves_error_text: false,
    };
}
