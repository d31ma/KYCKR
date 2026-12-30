use super::started_job_language::StartedJobLanguage;

pub(super) struct Dart;

impl Dart {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "dart",
        program: ("dart", "--version"),
        model: (
            "server/models/Copy.dart",
            r"class Copy {
  final String title;

  const Copy(this.title);
}
",
        ),
        worker: r#"import 'dart:io';

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
class Handler {
  @StartsJob("copy")
  Map<String, Object?>? POST() {
    File('__RUNS__').writeAsStringSync('run\n', mode: FileMode.append, flush: true);
    return __ANSWER__;
  }
}
"#,
        copy: "{'title': 'night copy'}",
        nothing: "null",
        job: r#"import 'models/Copy.dart';

@Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
class Handler {
  Future<Object?> POST(Copy copied) async {
    await Future<void>.delayed(const Duration(seconds: __SECONDS__));
    return {'title': copied.title};
  }
}
"#,
        fails: r#"@Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
class Handler {
  Object? POST() {
    throw StateError('the source is away');
  }
}
"#,
        saves_error_text: false,
    };
    pub(super) const RETURNS_PLAIN_MODEL: StartedJobLanguage = StartedJobLanguage {
        worker: r#"import 'dart:io';
import 'models/Copy.dart';

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
class Handler {
  @StartsJob("copy")
  Copy? POST() {
    File('__RUNS__').writeAsStringSync('run\n', mode: FileMode.append, flush: true);
    return __ANSWER__;
  }
}
"#,
        copy: "const Copy('night copy')",
        ..Self::LANGUAGE
    };
}
