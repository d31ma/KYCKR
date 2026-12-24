use super::JobWorker;

pub(super) struct DartWorker;

impl DartWorker {
    pub(super) const EXTENSION: &'static str = "dart";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.dart",
        r"class Mirror {
  final String name;

  const Mirror(this.name);
}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.dart",
        r#"import 'models/Mirror.dart';

@Job({"mostseconds":60})
class Handler {
  Object? POST(Mirror mirror) {
    if (mirror.name != 'photos') {
      throw StateError('the job input did not arrive');
    }
    return {'name': mirror.name};
  }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.dart",
        r#"import 'package:shelf/shelf.dart';
import 'models/Mirror.dart';

@Job({"mostseconds":60})
class Handler {
  Object? POST(Request request, Mirror mirror) {
    if (mirror.name != 'photos') {
      throw StateError('the job input did not arrive');
    }
    return {'name': mirror.name};
  }
}
"#,
    );

    async fn proves(worker: (&'static str, &'static str)) {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
        .runs_its_job()
        .await;
    }
}

#[tokio::test]
#[ignore = "KYCKR-54: a Dart job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    DartWorker::proves(DartWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Dart job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    DartWorker::proves(DartWorker::TAKES_REQUEST_AND_MODEL).await;
}
