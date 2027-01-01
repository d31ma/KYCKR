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
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.dart",
        r"@Service
class MirrorNamesService {
  String expected() {
    return 'photos';
  }
}
",
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.dart",
        r#"import 'models/Mirror.dart';

@Job({"mostseconds":60})
class Handler {
  @Needs
  final MirrorNamesService names;

  Object? POST(Mirror mirror) {
    if (mirror.name != names.expected()) {
      throw StateError('the job input did not arrive');
    }
    return {'name': mirror.name};
  }
}
"#,
    );

    fn with(worker: (&'static str, &'static str)) -> JobWorker {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
    }

    async fn proves(worker: (&'static str, &'static str)) {
        Self::with(worker).runs_its_job().await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    DartWorker::proves(DartWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    DartWorker::proves(DartWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    DartWorker::with(DartWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(DartWorker::SERVICE)
        .await;
}
