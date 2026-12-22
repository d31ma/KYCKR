#![allow(clippy::expect_used)]

use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{
    HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
    YonIsolationPolicy,
};
use std::path::Path;
use std::time::Duration;
use yckr_contracts::{HandlerRequest, HttpMethod};

struct GoPreludeNames;

impl GoPreludeNames {
    const HANDLER_PATH: &'static str = "server/workers/progress.go";
    const HANDLER: &'static str = "import \"net/http\"\n\ntype Handler struct{}\n\nfunc (Handler) POST(request *http.Request) any {\n\treturn map[string]int{\"done\": 1}\n}\n";

    fn usable() -> bool {
        Toolchain::checked("go", ProgramProbe::answers("go", "version"))
    }

    fn write(root: &Path, relative: &str, source: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, source).expect("source");
    }

    async fn outcome(model: &str, source: &str) -> Result<String, String> {
        let root = tempfile::tempdir().expect("project");
        Self::write(root.path(), Self::HANDLER_PATH, Self::HANDLER);
        Self::write(root.path(), &format!("server/models/{model}.go"), source);
        let handler = HandlerSource::discover(root.path(), Self::HANDLER_PATH)
            .map_err(|failure| failure.to_string())?;
        let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation: YonIsolationPolicy::Process,
            default_timeout: Duration::from_mins(1),
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor");
        let request = HandlerRequest::route("names", "/progress", HttpMethod::Post);
        supervisor
            .invoke(&handler, &request, &HandlerCancellation::default())
            .await
            .map(|response| response.body.map(|body| body.data).unwrap_or_default())
            .map_err(|failure| failure.to_string())
    }

    async fn verify_refused(name: &str) {
        let source = format!("type {name} struct {{\n\tDone int `json:\"done\"`\n}}\n");
        let failure = Self::outcome(name, &source)
            .await
            .expect_err("the name is taken");
        assert!(failure.contains("KY1380"), "{failure}");
        assert!(
            failure.contains(&format!("'{name}' in 'server/models/{name}.go'")),
            "{failure}"
        );
        assert!(!failure.contains("YC2004"), "{failure}");
    }
}

#[tokio::test]
async fn a_go_model_with_the_name_of_a_prelude_type_is_refused_with_ky1380() {
    if !GoPreludeNames::usable() {
        return;
    }
    GoPreludeNames::verify_refused("JobProgress").await;
}

#[tokio::test]
async fn a_go_model_with_the_name_of_a_prelude_function_is_refused_with_ky1380() {
    if !GoPreludeNames::usable() {
        return;
    }
    GoPreludeNames::verify_refused("Relay").await;
}

#[tokio::test]
async fn a_go_model_that_only_mentions_a_prelude_type_in_a_comment_still_builds() {
    if !GoPreludeNames::usable() {
        return;
    }
    let source = "/*\ntype JobProgress struct{}\n*/\ntype CopyProgress struct {\n\tDone int `json:\"done\"`\n}\n";
    let answer = GoPreludeNames::outcome("CopyProgress", source).await;
    assert_eq!(answer.as_deref(), Ok(r#"{"done":1}"#));
}
