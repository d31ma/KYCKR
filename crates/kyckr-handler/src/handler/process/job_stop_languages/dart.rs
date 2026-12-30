use super::JobStopLanguages;

struct Dart;

impl Dart {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "dart",
        programs: &[("dart", "--version")],
        tells_its_id: r"class Handler {
  Object? POST() {
    return {'id': JobProgress.stopped() ? 'stopped' : JobProgress.jobId()};
  }
}
",
        cleans_up: r"import 'dart:io';

class Handler {
  Object? POST() {
    final progress = Platform.environment['KYCKR_JOB_PROGRESS'];
    File('$progress.started').writeAsStringSync('');
    while (!JobProgress.stopped()) {
      sleep(const Duration(milliseconds: 20));
    }
    File('$progress.cleaned').writeAsStringSync('');
    return {'cleaned': true};
  }
}
",
        fails: r"class Handler {
  Object? POST() {
    throw StateError('the disk is full');
  }
}
",
    };
}

#[tokio::test]
#[ignore = "KYCKR-204: a Dart job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Dart::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: a Dart job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Dart::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: a Dart job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Dart::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-204: a Dart job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Dart::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
