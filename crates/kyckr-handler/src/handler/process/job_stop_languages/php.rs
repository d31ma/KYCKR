use super::JobStopLanguages;

struct Php;

impl Php {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "php",
        programs: &[("php-cgi", "--version")],
        tells_its_id: r"<?php
final class Handler
{
    public static function POST(): array
    {
        return ['id' => JobProgress::stopped() ? 'stopped' : JobProgress::jobId()];
    }
}
",
        cleans_up: r"<?php
final class Handler
{
    public static function POST(): array
    {
        $progress = getenv('KYCKR_JOB_PROGRESS');
        touch($progress . '.started');
        while (!JobProgress::stopped()) {
            usleep(20000);
        }
        touch($progress . '.cleaned');
        return [];
    }
}
",
        fails: r"<?php
final class Handler
{
    public static function POST(): array
    {
        throw new \RuntimeException('the disk is full');
    }
}
",
    };
}

#[tokio::test]
#[ignore = "KYCKR-202: a PHP job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Php::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a PHP job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Php::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a PHP job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Php::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a PHP job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Php::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
