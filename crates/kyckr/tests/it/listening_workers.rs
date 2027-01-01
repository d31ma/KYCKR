#![allow(clippy::expect_used)]

use crate::worker_needs::NeedingWorker;

struct ListeningWorker {
    language: NeedingWorker,
    model: &'static str,
    service: &'static str,
    worker: &'static str,
}

impl ListeningWorker {
    const JAVASCRIPT: Self = Self {
        language: NeedingWorker::JAVASCRIPT,
        model: r"/**
 * @typedef {Object} Mirror
 * @property {string} name
 */
export {}
",
        service: r"@Service
export default class MirrorNamesService {
  /** @returns {number} */
  total() {
    return 42
  }

  /** @param {Mirror} mirror */
  @OnEvent
  keep(mirror) {}
}
",
        worker: r#"@Job({"mostseconds":60})
export class Handler {
  /** @type {MirrorNamesService} */
  @Needs
  mirrorNamesService;

  /**
   * @param {Request} request
   * @returns {number}
   */
  POST(request) {
    return request instanceof Request ? this.mirrorNamesService.total() : 0
  }
}
"#,
    };
    const TYPESCRIPT: Self = Self {
        language: NeedingWorker::TYPESCRIPT,
        model: r"export interface Mirror {
  name: string;
}
",
        service: r"import type { Mirror } from '/models/Mirror.ts';

@Service
export default class MirrorNamesService {
  total(): number {
    return 42
  }

  @OnEvent
  keep(mirror: Mirror): void {}
}
",
        worker: r#"@Job({"mostseconds":60})
export class Handler {
  @Needs
  names!: MirrorNamesService;

  POST(request: Request): number {
    return request instanceof Request ? this.names.total() : 0
  }
}
"#,
    };
    const PYTHON: Self = Self {
        language: NeedingWorker::PYTHON,
        model: r"from dataclasses import dataclass


@dataclass
class Mirror:
    name: str
",
        service: r"from models import Mirror


@service
class MirrorNamesService:
    def total(self) -> int:
        return 42

    @on_event
    def keep(self, mirror: Mirror) -> None:
        pass
",
        worker: r#"from typing import Annotated


@job({"mostseconds":60})
class Handler:
    names: Annotated[MirrorNamesService, needs]

    def POST(self, request) -> int:
        return self.names.total() if request.get_method() == "POST" else 0
"#,
    };
    const RUBY: Self = Self {
        language: NeedingWorker::RUBY,
        model: r"# @!attribute [r] name
#   @return [String]
Mirror = Data.define(:name)
",
        service: r"#[Service]
class MirrorNamesService
  # @return [Integer]
  def total
    42
  end

  #[OnEvent]
  # @param mirror [Mirror]
  # @return [void]
  def keep(mirror)
    nil
  end
end
",
        worker: r#"#[Job({"mostseconds":60})]
class Handler
  #[Needs]
  # @return [MirrorNamesService]
  attr_reader :names

  # @param request [Object]
  # @return [Integer]
  def POST(request)
    request.method == "POST" ? names.total : 0
  end
end
"#,
    };

    const KOTLIN: Self = Self {
        language: NeedingWorker::KOTLIN,
        model: r"data class Mirror(val name: String)
",
        service: r"import models.Mirror

@Service
class MirrorNamesService {
    fun total(): Int = 42

    @OnEvent
    fun keep(mirror: Mirror) {
    }
}
",
        worker: r#"@Job({"mostseconds":60})
class Handler {
    @Needs
    val names: MirrorNamesService

    fun POST() {
        check(names.total() == 42)
    }
}
"#,
    };
    const NO_VALUE: &'static str = "null";

    async fn takes_the_native_request(&self) {
        self.answers(NeedingWorker::ANSWER).await;
    }

    async fn answers(&self, expected: &str) {
        if self.language.skipped() {
            return;
        }
        let root = tempfile::tempdir().expect("project");
        for (folder, source) in [
            ("models/Mirror", self.model),
            ("services/MirrorNamesService", self.service),
            ("workers/mirror", self.worker),
        ] {
            let file = root.path().join(self.relative(folder));
            std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
            std::fs::write(file, source).expect("source");
        }
        let worker = self.relative("workers/mirror");
        let answer = self.language.invoke(root.path(), &worker).await;
        assert_eq!(answer.trim(), expected, "{worker}");
    }

    fn relative(&self, name: &str) -> String {
        format!("server/{name}.{}", self.language.extension)
    }
}

#[tokio::test]
async fn a_javascript_worker_beside_a_listener_takes_the_native_request() {
    ListeningWorker::JAVASCRIPT.takes_the_native_request().await;
}

#[tokio::test]
async fn a_typescript_worker_beside_a_listener_takes_the_native_request() {
    ListeningWorker::TYPESCRIPT.takes_the_native_request().await;
}

#[tokio::test]
async fn a_python_worker_beside_a_listener_takes_the_native_request() {
    ListeningWorker::PYTHON.takes_the_native_request().await;
}

#[tokio::test]
async fn a_ruby_worker_beside_a_listener_takes_the_native_request() {
    ListeningWorker::RUBY.takes_the_native_request().await;
}

#[tokio::test]
async fn a_kotlin_worker_beside_a_listener_that_returns_nothing_answers_null() {
    let worker = ListeningWorker::KOTLIN;
    worker.answers(ListeningWorker::NO_VALUE).await;
}
