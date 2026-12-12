#![allow(clippy::expect_used)]

use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use std::path::Path;
use yckr_contracts::{HandlerRequest, HttpMethod};

struct GroovyMemberCheck;

impl GroovyMemberCheck {
    const FILES: [(&'static str, &'static str); 3] = [
        (
            "server/services/CounterService.groovy",
            "@Service\nclass CounterService {\n    int count = 0\n    void increment() { count += 1 }\n}\n",
        ),
        (
            "server/tests/CounterTestSetup.groovy",
            "@TestSetup\nclass CounterTestSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) {\n        return new Behaviors.Configuration([:], [:], [:], null, null)\n    }\n}\n",
        ),
        (
            Self::UNIT_PATH,
            "@Test(CounterTestSetup.class, {\"partition\":\"tests\"})\nclass CounterServiceTest {\n    void testBareMembersUpdateCount() {\n        CounterService counter = new CounterService()\n        counter.increment()\n        counter.increment()\n        Assert.equals(2, counter.count)\n    }\n}\n",
        ),
    ];
    const UNIT_PATH: &'static str = "server/tests/CounterServiceTest.groovy";
    const COMPILER: &'static str = "groovyc";
    const VERSION_FLAG: &'static str = "--version";
    const RECORDED_CALL: &'static str = "CounterService.increment";

    fn compiler_is_available() -> bool {
        let found = ProgramProbe::answers(Self::COMPILER, Self::VERSION_FLAG);
        Toolchain::checked(Self::COMPILER, found)
    }

    fn write(root: &Path, relative: &str, source: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture folder");
        std::fs::write(path, source).expect("Groovy fixture");
    }

    async fn report() -> serde_json::Value {
        let root = tempfile::tempdir().expect("Groovy project");
        for (relative, source) in Self::FILES {
            Self::write(root.path(), relative, source);
        }
        let source =
            HandlerSource::discover(root.path(), Self::UNIT_PATH).expect("Groovy test discovery");
        let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions::default())
            .expect("supervised Groovy runtime");
        let response = supervisor
            .invoke(
                &source,
                &HandlerRequest::route("bare_members", "/", HttpMethod::Post),
                &HandlerCancellation::default(),
            )
            .await
            .expect("Groovy runtime invocation");
        assert!(response.error.is_none(), "{:?}", response.error);
        let body = response.body.expect("Groovy result").data;
        serde_json::from_str(&body).expect("Groovy JSON result")
    }
}

#[tokio::test]
async fn groovy_bare_service_calls_are_recorded_by_runtime() {
    if !GroovyMemberCheck::compiler_is_available() {
        return;
    }
    let report = GroovyMemberCheck::report().await;
    let cases = report["cases"].as_array().expect("Groovy cases");
    assert_eq!(cases.len(), 1, "{report}");
    assert_eq!(cases[0]["passed"], true, "{report}");
    let called = cases[0]["called"]
        .as_array()
        .expect("actual recorded calls");
    assert!(
        called.contains(&serde_json::Value::String(String::from(
            GroovyMemberCheck::RECORDED_CALL
        ))),
        "{report}"
    );
}
