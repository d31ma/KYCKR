#![allow(clippy::expect_used)]

use super::job_progress_languages::JobProgressLanguages;
use super::job_stop_languages::StoppedJobRun;
use super::{HandlerCancellation, JobProcess};
use std::fs;
use std::time::Duration;

struct JobStopFileTests;

impl JobStopFileTests {
    const PHP: &'static str = "php";
    const STOP: &'static str = ".stop";

    const WAITS_FOR_THE_FILE: &'static str = r"<?php
final class Handler
{
    public static function POST(): array
    {
        $progress = getenv('KYCKR_JOB_PROGRESS');
        touch($progress . '.started');
        while (!file_exists($progress . '.stop')) {
            usleep(20000);
        }
        touch($progress . '.cleaned');
        return [];
    }
}
";

    const LOOKS_FOR_THE_FILE: &'static str = r"<?php
final class Handler
{
    public static function POST(): array
    {
        return ['stopped' => file_exists(getenv('KYCKR_JOB_PROGRESS') . '.stop')];
    }
}
";

    fn usable() -> bool {
        JobProgressLanguages::usable("php-cgi", "--version")
    }
}

#[tokio::test]
async fn a_stopped_job_finds_its_stop_file_and_cleans_up_in_time() {
    if !JobStopFileTests::usable() {
        return;
    }
    let run = StoppedJobRun::of(JobStopFileTests::PHP, JobStopFileTests::WAITS_FOR_THE_FILE).await;
    run.cleaned_up_in_time();
}

#[tokio::test]
async fn the_stop_file_is_gone_after_the_run() {
    if !JobStopFileTests::usable() {
        return;
    }
    let run = StoppedJobRun::of(JobStopFileTests::PHP, JobStopFileTests::WAITS_FOR_THE_FILE).await;
    run.cleaned_up_in_time();
    assert!(!run.file(JobStopFileTests::STOP).exists());
}

#[tokio::test]
async fn a_stop_file_of_an_earlier_run_is_removed_before_the_run() {
    if !JobStopFileTests::usable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let earlier = root.path().join("progress.json.stop");
    fs::write(&earlier, "").expect("earlier stop file");
    let source = JobProgressLanguages::source(
        &root,
        JobStopFileTests::PHP,
        JobStopFileTests::LOOKS_FOR_THE_FILE,
    );
    let outcome = JobProcess::new(Duration::from_mins(1), HandlerCancellation::default())
        .with_progress_file(root.path().join("progress.json"))
        .run(
            &JobProgressLanguages::supervisor(16),
            &source,
            &JobProgressLanguages::request(""),
        )
        .await;
    assert_eq!(
        JobProgressLanguages::finished_body(&outcome)["stopped"],
        false
    );
    assert!(!earlier.exists());
}
