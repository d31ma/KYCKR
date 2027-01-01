use super::JobWorker;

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
async fn a_worker_that_needs_a_service_takes_its_model() {
    RubyWorker::with(RubyWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(RubyWorker::SERVICE)
        .await;
}
