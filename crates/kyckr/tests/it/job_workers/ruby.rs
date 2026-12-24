use super::JobWorker;
use crate::job_languages::{JobLanguage, JobLanguageProject, starts_lists_and_changes_hosts};

pub(super) struct RubyWorker;

impl RubyWorker {
    pub(super) const EXTENSION: &'static str = "rb";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.rb",
        r"# @!attribute [r] name
#   @return [String]
Mirror = Data.define(:name)
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.rb",
        r#"#[Job({"mostseconds":60})]
class Handler
  # @param mirror [Mirror]
  # @return [Hash]
  def self.POST(mirror)
    raise "the job input did not arrive" if mirror.name != "photos"
    { "name" => mirror.name }
  end
end
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.rb",
        r#"#[Job({"mostseconds":60})]
class Handler
  # @param request [Object]
  # @param mirror [Mirror]
  # @return [Hash]
  def self.POST(request, mirror)
    raise "the job input did not arrive" if mirror.name != "photos"
    { "name" => mirror.name }
  end
end
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.rb",
        r#"#[Service]
class MirrorNamesService
  # @return [String]
  def expected
    "photos"
  end
end
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.rb",
        r#"#[Job({"mostseconds":60})]
class Handler
  #[Needs]
  # @return [MirrorNamesService]
  attr_reader :names

  # @param mirror [Mirror]
  # @return [Hash]
  def POST(mirror)
    raise "the job input did not arrive" if mirror.name != names.expected
    { "name" => mirror.name }
  end
end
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

    async fn proves_with_service(worker: (&'static str, &'static str)) {
        let controller = JobLanguage::named(JobWorker::CONTROLLER);
        if !JobLanguage::named(Self::EXTENSION).available() || !controller.available() {
            return;
        }
        let project = JobLanguageProject::create(controller);
        Self::with(worker).place(&project);
        let (relative, source) = Self::SERVICE;
        project.write(relative, source);
        starts_lists_and_changes_hosts(&project, Self::EXTENSION).await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    RubyWorker::proves(RubyWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    RubyWorker::proves(RubyWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-141: the generated Handler of a worker with Needs passes the request in place of the model"]
async fn a_worker_that_needs_a_service_takes_its_model() {
    RubyWorker::proves_with_service(RubyWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE).await;
}
