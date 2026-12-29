use super::started_job_language::StartedJobLanguage;

pub(super) struct Php;

impl Php {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "php",
        program: ("php-cgi", "--version"),
        model: (
            "server/models/Copy.php",
            r"<?php
class Copy {
    public function __construct(public string $title) {}
}
",
        ),
        worker: r#"<?php
use Models\Copy;

#[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
final class Handler
{
    #[StartsJob("copy")]
    public static function POST(): ?Copy
    {
        file_put_contents('__RUNS__', "run\n", FILE_APPEND);
        return __ANSWER__;
    }
}
"#,
        copy: "new Copy('night copy')",
        nothing: "null",
        job: r#"<?php
use Models\Copy;

#[Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})]
final class Handler
{
    public static function POST(Copy $copied): array
    {
        sleep(__SECONDS__);
        return ['title' => $copied->title];
    }
}
"#,
        fails: r#"<?php
#[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]
final class Handler
{
    public static function POST(): array
    {
        throw new \RuntimeException('the source is away');
    }
}
"#,
        saves_error_text: false,
    };
}
