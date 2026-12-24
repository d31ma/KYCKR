use super::JobProgressLanguages;

struct Php;

impl Php {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "php",
        programs: &[("php-cgi", "--version")],
        worker: r#"<?php
final class Handler
{
    public static function POST(): array
    {
        JobProgress::report(3, 9, "bytes", "copying");
        JobProgress::report(4, 9, "bytes", "copying");
        JobProgress::report(9, 9, "bytes", "");
        return ['failed' => false];
    }
}
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: php has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Php::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: php has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Php::LANGUAGE.does_nothing_outside_a_job().await;
}
