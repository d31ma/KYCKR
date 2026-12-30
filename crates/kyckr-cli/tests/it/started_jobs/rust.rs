use super::started_job_language::StartedJobLanguage;

pub(super) struct Rust;

impl Rust {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "rs",
        program: ("rustc", "--version"),
        model: (
            "server/models/Copy.rs",
            r"pub struct Copy {
    pub title: String,
}
",
        ),
        worker: r#"use std::io::Write;

#[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
struct Handler {}
impl Handler {
    #[StartsJob("copy")]
    fn POST() -> Option<Json> {
        let mut runs = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("__RUNS__")
            .expect("the runs file");
        runs.write_all(b"run\n").expect("one more run");
        __ANSWER__
    }
}
"#,
        copy: "Some(Json::map([(\"title\", \"night copy\")]))",
        nothing: "None",
        job: r#"use crate::models::Copy;

#[Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})]
struct Handler {}
impl Handler {
    fn POST(copied: Copy) -> Json {
        std::thread::sleep(std::time::Duration::from_secs(__SECONDS__));
        Json::map([("title", copied.title)])
    }
}
"#,
        fails: r#"#[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]
struct Handler {}
impl Handler {
    fn POST() -> Json {
        panic!("the source is away")
    }
}
"#,
        saves_error_text: false,
    };
    pub(super) const RETURNS_PLAIN_MODEL: StartedJobLanguage = StartedJobLanguage {
        worker: r#"use crate::models::Copy;
use std::io::Write;

#[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
struct Handler {}
impl Handler {
    #[StartsJob("copy")]
    fn POST() -> Option<Copy> {
        let mut runs = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("__RUNS__")
            .expect("the runs file");
        runs.write_all(b"run\n").expect("one more run");
        __ANSWER__
    }
}
"#,
        copy: "Some(Copy { title: String::from(\"night copy\") })",
        ..Self::LANGUAGE
    };
}
