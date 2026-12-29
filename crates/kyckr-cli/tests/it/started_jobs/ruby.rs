use super::started_job_language::StartedJobLanguage;

pub(super) struct Ruby;

impl Ruby {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "rb",
        program: ("ruby", "--version"),
        model: (
            "server/models/Copy.rb",
            r"# @!attribute [r] title
#   @return [String]
Copy = Data.define(:title)
",
        ),
        worker: r##"#[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]
class Handler
  # @return [Copy, nil]
  #[StartsJob("copy")]
  def self.POST
    File.write("__RUNS__", "run\n", mode: "a")
    __ANSWER__
  end
end
"##,
        copy: "Copy.new(title: \"night copy\")",
        nothing: "nil",
        job: r##"#[Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})]
class Handler
  # @param copied [Copy]
  # @return [Hash]
  def self.POST(copied)
    sleep(__SECONDS__)
    { "title" => copied.title }
  end
end
"##,
        fails: r##"#[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]
class Handler
  def self.POST
    raise "the source is away"
  end
end
"##,
        saves_error_text: false,
    };
}
