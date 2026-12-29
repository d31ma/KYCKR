use super::started_job_language::StartedJobLanguage;

pub(super) struct Python;

impl Python {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "py",
        program: ("python3", "--version"),
        model: (
            "server/models/Copy.py",
            r"from dataclasses import dataclass


@dataclass
class Copy:
    title: str
",
        ),
        worker: r#"from models import Copy


@schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
class Handler:
    @staticmethod
    @starts_job("copy")
    def POST() -> Copy | None:
        with open("__RUNS__", "a", encoding="utf-8") as runs:
            runs.write("run\n")
        return __ANSWER__
"#,
        copy: "Copy(title=\"night copy\")",
        nothing: "None",
        job: r#"import time
from models import Copy


@job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
class Handler:
    @staticmethod
    def POST(copied: Copy):
        time.sleep(__SECONDS__)
        return {"title": copied.title}
"#,
        fails: r#"@job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
class Handler:
    @staticmethod
    def POST():
        raise ValueError("the source is away")
"#,
        saves_error_text: false,
    };
}
