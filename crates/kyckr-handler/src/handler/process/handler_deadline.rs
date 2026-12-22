use crate::Failure;
use crate::KyckrCode;
use serde_json::Value;
use std::time::Duration;
use yckr_core::failure::diagnostic;

pub(super) struct HandlerDeadline;

impl HandlerDeadline {
    pub(super) const DEFAULT: Duration = Duration::from_secs(30);
    pub(super) const LARGEST: Duration = Duration::from_secs(Self::LARGEST_SECONDS);
    const SMALLEST_SECONDS: u64 = 1;
    const LARGEST_SECONDS: u64 = 300;
    const POINTER: &'static str = "/yon/handlers/deadlineseconds";
    const PROPERTY: &'static str = "handlers.deadlineseconds";
    const FAILURE_CODE: u16 = 2213;

    pub(super) fn from_document(document: &Value) -> Result<Duration, Failure> {
        document
            .pointer(Self::POINTER)
            .map_or(Ok(Self::DEFAULT), Self::parse)
    }

    fn parse(value: &Value) -> Result<Duration, Failure> {
        value
            .as_u64()
            .filter(|seconds| (Self::SMALLEST_SECONDS..=Self::LARGEST_SECONDS).contains(seconds))
            .map(Duration::from_secs)
            .ok_or_else(Self::invalid)
    }

    fn invalid() -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::FAILURE_CODE),
            format!(
                "{} must be a whole number from {} to {}.",
                Self::PROPERTY,
                Self::SMALLEST_SECONDS,
                Self::LARGEST_SECONDS
            ),
            Some(format!(
                "Correct {} in server/application.json, or remove it to use {} seconds.",
                Self::PROPERTY,
                Self::DEFAULT.as_secs()
            )),
            None,
        ))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::HandlerDeadline;
    use crate::handler::{
        HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
    };
    use crate::{ApplicationConfig, Failure};
    use std::time::{Duration, Instant};
    use yckr_contracts::{HandlerRequest, HttpMethod};
    use yckr_serve::server_response::ServerResponse;

    struct DeadlineProject {
        root: tempfile::TempDir,
    }

    impl DeadlineProject {
        const HANDLER: &'static str = "server/workers/slow.js";
        const SLOW_ANSWER: &'static str = "export class Handler {\n  static async GET() {\n    await new Promise((resolve) => setTimeout(resolve, 10000))\n    return { ok: true }\n  }\n}\n";
        const QUICK_HANDLER: &'static str = "server/workers/quick.js";
        const QUICK_ANSWER: &'static str =
            "export class Handler {\n  static async GET() {\n    return { ok: true }\n  }\n}\n";
        const SLOW_STREAM: &'static str = "export class Handler {\n  static async *GET() {\n    yield { tick: 1 }\n    await new Promise((resolve) => setTimeout(resolve, 10000))\n    yield { tick: 2 }\n  }\n}\n";

        fn new(settings: &str) -> Self {
            let root = tempfile::tempdir().expect("project");
            std::fs::create_dir_all(root.path().join("server/workers")).expect("server folder");
            std::fs::write(root.path().join("server/application.json"), settings)
                .expect("application.json");
            Self { root }
        }

        fn options(&self) -> Result<HandlerSupervisorOptions, Failure> {
            let application = ApplicationConfig::load(self.root.path()).expect("application");
            HandlerSupervisorOptions::from_application(application)
        }

        fn supervisor(&self) -> HandlerSupervisor {
            HandlerSupervisor::new(self.options().expect("options")).expect("supervisor")
        }

        fn source(&self, text: &str) -> HandlerSource {
            std::fs::write(self.root.path().join(Self::HANDLER), text).expect("handler");
            HandlerSource::discover(self.root.path(), Self::HANDLER).expect("handler source")
        }

        fn request() -> HandlerRequest {
            HandlerRequest::route("slow_call", "/slow", HttpMethod::Get)
        }
    }

    fn assert_accepted(settings: &str, seconds: u64) {
        let options = DeadlineProject::new(settings).options().expect("options");
        assert_eq!(
            options.default_timeout,
            Duration::from_secs(seconds),
            "{settings}"
        );
        HandlerSupervisor::new(options).expect("supervisor");
    }

    fn assert_refused(value: &str) {
        let settings = format!(r#"{{"handlers":{{"deadlineseconds":{value}}}}}"#);
        let failure = DeadlineProject::new(&settings)
            .options()
            .expect_err("refused deadline");
        let text = failure.to_string();
        assert!(text.contains("KY2213"), "{text}");
        assert!(text.contains("handlers.deadlineseconds"), "{text}");
    }

    #[test]
    fn the_default_is_thirty_seconds() {
        assert_accepted("{}", 30);
        assert_accepted(r#"{"handlers":{"loglevel":"warn"}}"#, 30);
        assert_eq!(
            HandlerSupervisorOptions::default().default_timeout,
            HandlerDeadline::DEFAULT
        );
    }

    #[test]
    fn one_second_is_accepted() {
        assert_accepted(r#"{"handlers":{"deadlineseconds":1}}"#, 1);
    }

    #[test]
    fn three_hundred_seconds_are_accepted() {
        assert_accepted(r#"{"handlers":{"deadlineseconds":300}}"#, 300);
    }

    #[test]
    fn zero_is_refused() {
        assert_refused("0");
    }

    #[test]
    fn a_negative_number_is_refused() {
        assert_refused("-1");
    }

    #[test]
    fn three_hundred_and_one_seconds_are_refused() {
        assert_refused("301");
    }

    #[test]
    fn a_fraction_is_refused() {
        assert_refused("1.5");
    }

    #[test]
    fn text_is_refused() {
        assert_refused(r#""30""#);
    }

    #[test]
    fn a_longer_setting_gives_every_call_more_than_thirty_seconds() {
        let project = DeadlineProject::new(r#"{"handlers":{"deadlineseconds":300}}"#);
        let started = tokio::time::Instant::now();
        let deadline = project
            .supervisor()
            .invocation_deadline(&DeadlineProject::request());
        assert!(deadline >= started + Duration::from_mins(5));
    }

    #[tokio::test]
    async fn a_handler_that_needs_longer_than_the_setting_gives_504() {
        let project = DeadlineProject::new(r#"{"handlers":{"deadlineseconds":1}}"#);
        let source = project.source(DeadlineProject::SLOW_ANSWER);
        let failure = project
            .supervisor()
            .invoke(
                &source,
                &DeadlineProject::request(),
                &HandlerCancellation::default(),
            )
            .await
            .expect_err("the handler needs ten seconds");
        assert!(failure.to_string().contains("KY2110"), "{failure}");
        let answer = ServerResponse::failure_answer("Handler execution", "slow_call", &failure);
        assert_eq!(answer.status(), 504);
    }

    #[tokio::test]
    async fn a_long_call_leaves_every_normal_place_free() {
        let settings = r#"{"handlers":{"deadlineseconds":5}}"#;
        let project = DeadlineProject::new(settings);
        let mut options = project.options().expect("options");
        options.max_concurrency = 1;
        let supervisor = HandlerSupervisor::new(options).expect("supervisor");
        let slow = project.source(DeadlineProject::SLOW_ANSWER);
        let request = DeadlineProject::request();
        let cancellation = HandlerCancellation::default();
        let long_call =
            supervisor.invoke_for(&slow, &request, Some(Duration::from_mins(1)), &cancellation);
        let normal_call = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            std::fs::write(
                project.root.path().join(DeadlineProject::QUICK_HANDLER),
                DeadlineProject::QUICK_ANSWER,
            )
            .expect("quick handler");
            let quick =
                HandlerSource::discover(project.root.path(), DeadlineProject::QUICK_HANDLER)
                    .expect("quick source");
            let answer = supervisor.invoke(&quick, &request, &cancellation).await;
            (answer, Instant::now())
        };
        let long_call = async { (long_call.await, Instant::now()) };
        let ((long_answer, long_end), (normal_answer, normal_end)) =
            tokio::join!(long_call, normal_call);
        long_answer.expect("the long call has more than five seconds");
        normal_answer.expect("the normal call has its own place");
        assert!(normal_end < long_end);
    }

    #[tokio::test]
    async fn a_stream_ends_at_the_setting() {
        let project = DeadlineProject::new(r#"{"handlers":{"deadlineseconds":1}}"#);
        let source = project.source(DeadlineProject::SLOW_STREAM);
        let (events, _received) = tokio::sync::mpsc::channel(4);
        let started = Instant::now();
        let failure = project
            .supervisor()
            .invoke_streaming(&source, &DeadlineProject::request(), events)
            .await
            .expect_err("the stream needs ten seconds");
        assert!(failure.to_string().contains("KY2110"), "{failure}");
        assert!(started.elapsed() >= Duration::from_secs(1));
    }
}
