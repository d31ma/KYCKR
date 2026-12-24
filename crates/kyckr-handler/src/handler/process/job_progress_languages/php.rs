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

    const TWO_QUICK_REPORTS: JobProgressLanguages = JobProgressLanguages {
        extension: "php",
        programs: &[("php-cgi", "--version")],
        worker: r#"<?php
final class Handler
{
    public static function POST(): array
    {
        JobProgress::report(3, 9, "bytes", "copying");
        JobProgress::report(4, 9, "bytes", "copying");
        $written = json_decode(file_get_contents(getenv("KYCKR_JOB_PROGRESS")), true);
        JobProgress::report(9, 9, "bytes", "");
        return ['failed' => $written !== ['done' => 3, 'total' => 9, 'unit' => 'bytes', 'text' => 'copying']];
    }
}
"#,
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Php::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Php::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_soon_after_another_is_not_written() {
    Php::TWO_QUICK_REPORTS.reports_to_the_named_file().await;
}
