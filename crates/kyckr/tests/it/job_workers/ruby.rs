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
#[ignore = "KYCKR-54: a Ruby job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    RubyWorker::proves(RubyWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Ruby job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    RubyWorker::proves(RubyWorker::TAKES_REQUEST_AND_MODEL).await;
}
