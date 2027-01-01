mod firecracker_isolation;
mod property_names;
mod warm_settings;

pub use firecracker_isolation::FirecrackerIsolation;
pub use warm_settings::WarmSettings;

use super::readiness::BackendLanguage;
use crate::Failure;
use crate::KyckrCode;
use crate::handler::HandlerLanguage;
use property_names::PropertyNames;
use serde_json::Value;
use std::ffi::{OsStr, OsString};
use yckr_core::failure::diagnostic;
use yckr_source::application::ApplicationConfig;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum YonIsolationPolicy {
    Warm(WarmSettings),
    Process,
    Firecracker(FirecrackerIsolation),
}

impl Default for YonIsolationPolicy {
    fn default() -> Self {
        Self::Warm(WarmSettings::default())
    }
}

impl YonIsolationPolicy {
    const SOURCE_HANDLER_LANGUAGES: [HandlerLanguage; 2] =
        [HandlerLanguage::JavaScript, HandlerLanguage::Python];
    const SOURCE_BACKEND_FAMILIES: [BackendLanguage; 2] =
        [BackendLanguage::JavaScript, BackendLanguage::Python];
    const MODES: [&'static str; 3] = ["warm", "process", "firecracker"];

    const DRIVER_SIGNAL: &str = "KYCKR_ISOLATION";
    const FLOOR_FLAG: &str = "--isolation-floor";

    pub fn from_application(application: &ApplicationConfig) -> Result<Self, Failure> {
        let document = Self::document_of(application)?;
        Self::from_document(&document)
    }

    pub(crate) fn from_document(document: &Value) -> Result<Self, Failure> {
        Self::from_lookup(|name| PropertyNames::read(document, name))
    }

    pub(crate) fn uses_direct_handler_protocol(&self) -> bool {
        self.firecracker_policy().is_none()
    }

    pub(crate) fn firecracker(&self) -> Option<&FirecrackerIsolation> {
        self.firecracker_policy()
    }

    pub(crate) fn warm(&self) -> Option<&WarmSettings> {
        self.warm_settings()
    }

    pub(super) fn from_lookup<F>(lookup: F) -> Result<Self, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let mode = Self::optional_unicode(&lookup, PropertyNames::MODE)?
            .unwrap_or_else(|| String::from("warm"));
        Self::check_known_mode(&mode)?;
        Self::check_values_belong_to(&mode, &lookup)?;
        Self::from_mode(&mode, &lookup)
    }

    pub(crate) fn document_of(application: &ApplicationConfig) -> Result<Value, Failure> {
        application
            .handler_json()
            .map_or(Ok(Value::Null), Self::parse_document)
    }

    fn parse_document(text: &str) -> Result<Value, Failure> {
        serde_json::from_str(text).map_err(|_| {
            Self::configuration_failure(
                "The handler settings in server/application.json cannot be read.",
            )
        })
    }

    pub fn check_floor(&self, floor: &str) -> Result<(), Failure> {
        Self::check_known_floor(floor)?;
        let mode = self.mode_name();
        Self::refuse_below_floor(mode, floor)
    }

    fn check_known_floor(floor: &str) -> Result<(), Failure> {
        if !Self::MODES.contains(&floor) {
            return Err(Self::configuration_failure(format!(
                "{} must be 'warm', 'process' or 'firecracker', not '{floor}'.",
                Self::FLOOR_FLAG
            )));
        }
        Ok(())
    }

    fn refuse_below_floor(mode: &str, floor: &str) -> Result<(), Failure> {
        let ranks = [mode, floor].map(Self::rank_of);
        if ranks[0] < ranks[1] {
            return Err(Self::configuration_failure(format!(
                "{} '{mode}' is weaker than the operator's {} '{floor}'.",
                PropertyNames::MODE,
                Self::FLOOR_FLAG
            )));
        }
        Ok(())
    }

    fn rank_of(mode: &str) -> usize {
        Self::MODES
            .iter()
            .position(|known| *known == mode)
            .unwrap_or_default()
    }

    fn mode_name(&self) -> &'static str {
        match self {
            Self::Warm(_) => "warm",
            Self::Process => "process",
            Self::Firecracker(_) => "firecracker",
        }
    }

    pub(crate) fn apply_backend_environment(&self, command: &mut tokio::process::Command) {
        command.envs(self.backend_environment());
    }

    pub(crate) fn validate_backend_language(
        &self,
        language: HandlerLanguage,
    ) -> Result<(), Failure> {
        let is_source_language = Self::SOURCE_HANDLER_LANGUAGES.contains(&language);
        self.check_source_language(is_source_language, language.name())
    }

    pub(crate) fn validate_backend_family(&self, language: BackendLanguage) -> Result<(), Failure> {
        let is_source_language = Self::SOURCE_BACKEND_FAMILIES.contains(&language);
        self.check_source_language(is_source_language, language.family())
    }

    fn parse_number<T>(
        value: Option<String>,
        name: &str,
        default: T,
        minimum: T,
        maximum: T,
    ) -> Result<T, Failure>
    where
        T: Copy + Ord + std::str::FromStr,
    {
        value.map_or(Ok(default), |value| {
            Self::parse_in_range(&value, name, minimum, maximum)
        })
    }

    fn parse_in_range<T>(value: &str, name: &str, minimum: T, maximum: T) -> Result<T, Failure>
    where
        T: Copy + Ord + std::str::FromStr,
    {
        let parsed = value.parse::<T>().map_err(|_| {
            Self::configuration_failure(format!("{name} must be a base-10 integer."))
        })?;
        let in_range = (minimum..=maximum).contains(&parsed);
        if !in_range {
            return Err(Self::configuration_failure(format!(
                "{name} is outside its supported range."
            )));
        }
        Ok(parsed)
    }

    fn firecracker_policy(&self) -> Option<&FirecrackerIsolation> {
        match self {
            Self::Firecracker(policy) => Some(policy),
            Self::Warm(_) | Self::Process => None,
        }
    }

    fn warm_settings(&self) -> Option<&WarmSettings> {
        match self {
            Self::Warm(settings) => Some(settings),
            Self::Process | Self::Firecracker(_) => None,
        }
    }

    fn check_known_mode(mode: &str) -> Result<(), Failure> {
        if !Self::MODES.contains(&mode) {
            return Err(Self::configuration_failure(format!(
                "{} must be 'warm', 'process' or 'firecracker', not '{mode}'.",
                PropertyNames::MODE
            )));
        }
        Ok(())
    }

    fn check_values_belong_to<F>(mode: &str, lookup: &F) -> Result<(), Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let foreign = PropertyNames::foreign_to(mode);
        let configured: Vec<&str> = foreign
            .into_iter()
            .filter(|name| lookup(name).is_some())
            .collect();
        Self::refuse_foreign_values(mode, &configured)
    }

    fn refuse_foreign_values(mode: &str, configured: &[&str]) -> Result<(), Failure> {
        if !configured.is_empty() {
            return Err(Self::configuration_failure(format!(
                "{} cannot be used when {} is '{mode}'.",
                configured.join(", "),
                PropertyNames::MODE
            )));
        }
        Ok(())
    }

    fn from_mode<F>(mode: &str, lookup: &F) -> Result<Self, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        match mode {
            "firecracker" => FirecrackerIsolation::from_lookup(lookup).map(Self::Firecracker),
            "process" => Ok(Self::Process),
            _ => WarmSettings::from_lookup(lookup).map(Self::Warm),
        }
    }

    fn backend_environment(&self) -> Option<(&'static str, &'static OsStr)> {
        self.firecracker_policy()
            .map(|_| (Self::DRIVER_SIGNAL, OsStr::new("firecracker")))
    }

    fn check_source_language(
        &self,
        is_source_language: bool,
        language_name: &str,
    ) -> Result<(), Failure> {
        let refused = [self.firecracker_policy().is_some(), !is_source_language] == [true, true];
        let failure = refused.then(|| Self::unsupported_language_failure(language_name));
        failure.map_or(Ok(()), Err)
    }

    fn optional_unicode<F>(lookup: &F, name: &str) -> Result<Option<String>, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        lookup(name)
            .map(|value| Self::unicode(value, name))
            .transpose()
    }

    fn unicode(value: OsString, name: &str) -> Result<String, Failure> {
        value
            .into_string()
            .map_err(|_| Self::configuration_failure(format!("{name} must contain valid Unicode.")))
    }

    fn configuration_failure(message: impl Into<String>) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2010),
            message,
            Some(String::from(
                "Set a complete handlers.isolation policy in server/application.json before starting the server.",
            )),
            None,
        ))
    }

    fn unsupported_language_failure(language_name: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2010),
            format!("Firecracker isolation cannot invoke a prepared {language_name} handler."),
            Some(String::from(
                "The current Firecracker driver contract transfers only project-contained \
                 JavaScript and Python source. Use warm or process isolation for TypeScript, Java, Groovy, \
                 PHP, Kotlin, C#, Rust, Ruby, Lua, or Go until an artifact-transfer contract is implemented.",
            )),
            None,
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{PropertyNames, WarmSettings, YonIsolationPolicy};
    use crate::handler::{BackendLanguage, HandlerLanguage};
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::time::Duration;
    use yckr_source::application::ApplicationConfig;

    fn parse(values: &[(&str, &str)]) -> Result<YonIsolationPolicy, crate::Failure> {
        let mut document = serde_json::json!({"yon": {}});
        for (name, value) in values {
            insert(&mut document, name, value);
        }
        YonIsolationPolicy::from_lookup(|name| PropertyNames::read(&document, name))
    }

    fn insert(document: &mut serde_json::Value, name: &str, value: &str) {
        let mut place = document.get_mut("yon").expect("namespace");
        for segment in name.split('.') {
            place = place
                .as_object_mut()
                .expect("object")
                .entry(segment)
                .or_insert_with(|| serde_json::json!({}));
        }
        *place = serde_json::Value::String(String::from(value));
    }

    fn from_application_file(text: &str) -> Result<YonIsolationPolicy, crate::Failure> {
        let directory = tempfile::tempdir().expect("project");
        std::fs::create_dir_all(directory.path().join("server")).expect("server folder");
        std::fs::write(directory.path().join("server/application.json"), text)
            .expect("application.json");
        let application = ApplicationConfig::load(directory.path()).expect("application");
        YonIsolationPolicy::from_application(&application)
    }

    #[test]
    fn application_json_numbers_set_the_warm_limits() {
        let policy = from_application_file(
            r#"{"handlers":{"isolation":{"mode":"warm","warm":{"maxrequests":5,"idleseconds":2}}}}"#,
        )
        .expect("warm policy");
        let settings = policy.warm().copied().expect("warm mode");
        assert_eq!(settings.max_requests, 5);
        assert_eq!(settings.idle_limit, std::time::Duration::from_secs(2));
    }

    #[test]
    fn application_json_selects_process_mode() {
        let policy = from_application_file(r#"{"handlers":{"isolation":{"mode":"process"}}}"#)
            .expect("process policy");
        assert_eq!(policy, YonIsolationPolicy::Process);
    }

    #[test]
    fn application_json_refuses_an_unknown_mode() {
        let failure = from_application_file(r#"{"handlers":{"isolation":{"mode":"container"}}}"#)
            .expect_err("unknown mode");
        let rendered = failure.to_string();
        assert!(rendered.contains("KY2010"), "{rendered}");
        assert!(rendered.contains("handlers.isolation.mode"), "{rendered}");
    }

    #[test]
    fn a_project_without_isolation_settings_runs_warm() {
        let policy = from_application_file("{}").expect("default policy");
        assert_eq!(policy, YonIsolationPolicy::default());
    }

    #[test]
    fn a_mode_at_or_above_the_floor_is_accepted() {
        let warm = YonIsolationPolicy::default();
        let process = YonIsolationPolicy::Process;
        assert!(warm.check_floor("warm").is_ok());
        assert!(process.check_floor("warm").is_ok());
        assert!(process.check_floor("process").is_ok());
    }

    #[test]
    fn a_mode_below_the_floor_names_both_values() {
        let cases = [
            (YonIsolationPolicy::default(), "process", "'warm'"),
            (YonIsolationPolicy::default(), "firecracker", "'warm'"),
            (YonIsolationPolicy::Process, "firecracker", "'process'"),
        ];
        for (policy, floor, mode) in cases {
            let rendered = policy
                .check_floor(floor)
                .expect_err("weaker mode")
                .to_string();
            assert!(rendered.contains("KY2010"), "{rendered}");
            assert!(rendered.contains(mode), "{rendered}");
            assert!(rendered.contains(&format!("'{floor}'")), "{rendered}");
        }
    }

    #[test]
    fn an_unknown_floor_is_refused() {
        let rendered = YonIsolationPolicy::Process
            .check_floor("container")
            .expect_err("unknown floor")
            .to_string();
        assert!(rendered.contains("KY2010"), "{rendered}");
    }

    #[test]
    fn the_policy_never_reads_the_process_environment() {
        let sources = [
            include_str!("isolation.rs"),
            include_str!("isolation/property_names.rs"),
            include_str!("isolation/warm_settings.rs"),
            include_str!("isolation/firecracker_isolation.rs"),
        ];
        let code = sources.map(|source| source.split("#[cfg(test)]").next().unwrap_or(source));
        let reads_environment = code.map(|text| text.contains("std::env::var"));
        assert_eq!(reads_environment, [false, false, false, false]);
    }

    fn is_refused(values: &[(&str, &str)], reason: &str) -> bool {
        parse(values)
            .expect_err(reason)
            .to_string()
            .contains("KY2010")
    }

    #[cfg(unix)]
    fn write_driver(driver: &std::path::Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(driver, script).expect("driver");
        fs::set_permissions(driver, fs::Permissions::from_mode(0o700)).expect("permissions");
    }

    #[test]
    fn warm_is_the_default_mode() {
        assert_eq!(
            parse(&[]).expect("default policy"),
            YonIsolationPolicy::Warm(WarmSettings::default())
        );
        assert_eq!(
            parse(&[("handlers.isolation.mode", "warm")]).expect("warm policy"),
            YonIsolationPolicy::default()
        );
        assert_eq!(
            parse(&[("handlers.isolation.mode", "process")]).expect("process policy"),
            YonIsolationPolicy::Process
        );
        assert!(YonIsolationPolicy::default().warm().is_some());
        assert!(YonIsolationPolicy::Process.warm().is_none());
    }

    #[test]
    fn warm_settings_are_bounded() {
        let policy = parse(&[
            ("handlers.isolation.warm.maxrequests", "5"),
            ("handlers.isolation.warm.idleseconds", "2"),
        ])
        .expect("warm settings");
        let settings = policy.warm().copied().expect("warm mode");
        assert_eq!(settings.max_requests, 5);
        assert_eq!(settings.idle_limit, std::time::Duration::from_secs(2));
        let defaults = WarmSettings::default();
        assert_eq!(defaults.max_requests, 1_000);
        assert_eq!(defaults.idle_limit, std::time::Duration::from_mins(1));
        for (name, value) in [
            ("handlers.isolation.warm.maxrequests", "0"),
            ("handlers.isolation.warm.maxrequests", "1000001"),
            ("handlers.isolation.warm.maxrequests", "many"),
            ("handlers.isolation.warm.idleseconds", "0"),
            ("handlers.isolation.warm.idleseconds", "3601"),
        ] {
            assert!(is_refused(&[(name, value)], "bounded warm setting"));
        }
    }

    #[test]
    fn warm_settings_belong_to_warm_mode_only() {
        for mode in ["process", "firecracker"] {
            for name in [
                "handlers.isolation.warm.maxrequests",
                "handlers.isolation.warm.idleseconds",
            ] {
                let rendered = parse(&[("handlers.isolation.mode", mode), (name, "5")])
                    .expect_err("warm value outside warm mode")
                    .to_string();
                assert!(rendered.contains("KY2010"), "{rendered}");
                assert!(rendered.contains(name), "{rendered}");
            }
        }
        assert!(is_refused(
            &[("handlers.isolation.firecracker.pool", "tenant_a")],
            "firecracker value in the default warm mode"
        ));
    }

    #[test]
    fn invalid_or_partial_policy_fails_closed() {
        for values in [
            vec![("handlers.isolation.mode", "container")],
            vec![("handlers.isolation.mode", "firecracker")],
            vec![("handlers.isolation.firecracker.driver", "/tmp/driver")],
            vec![
                ("handlers.isolation.mode", "process"),
                (
                    "handlers.isolation.firecracker.pool",
                    "configured-but-disabled",
                ),
            ],
            vec![
                ("handlers.isolation.mode", "warm"),
                ("handlers.isolation.firecracker.vcpus", "2"),
            ],
            vec![
                ("handlers.isolation.mode", "firecracker"),
                ("handlers.isolation.firecracker.driver", "relative/driver"),
            ],
        ] {
            assert!(is_refused(&values, "invalid policy"));
        }
        assert!(
            YonIsolationPolicy::configuration_failure("invalid")
                .to_string()
                .contains("KY2010")
        );
    }

    #[test]
    fn firecracker_support_is_limited_to_source_languages() {
        for local in [YonIsolationPolicy::Process, YonIsolationPolicy::default()] {
            assert!(
                local
                    .validate_backend_language(HandlerLanguage::Direct)
                    .is_ok()
            );
        }

        let firecracker = YonIsolationPolicy::Firecracker(super::FirecrackerIsolation {
            driver: std::path::PathBuf::from("driver"),
            pool: String::from("default"),
            vcpus: 1,
            memory_mib: 256,
        });
        for language in [HandlerLanguage::JavaScript, HandlerLanguage::Python] {
            assert!(firecracker.validate_backend_language(language).is_ok());
            assert!(matches!(language.adapter(), "javascript.v1" | "python.v1"));
        }
        for language in [
            HandlerLanguage::Ruby,
            HandlerLanguage::TypeScript,
            HandlerLanguage::Direct,
        ] {
            let failure = firecracker
                .validate_backend_language(language)
                .expect_err("prepared artifact must be refused");
            assert!(failure.to_string().contains("KY2010"), "{failure}");
        }
        for language in [BackendLanguage::JavaScript, BackendLanguage::Python] {
            assert!(firecracker.validate_backend_family(language).is_ok());
        }
        for language in [
            BackendLanguage::TypeScript,
            BackendLanguage::Java,
            BackendLanguage::Groovy,
            BackendLanguage::Php,
            BackendLanguage::Kotlin,
            BackendLanguage::CSharp,
            BackendLanguage::Rust,
            BackendLanguage::Go,
            BackendLanguage::Ruby,
            BackendLanguage::Lua,
            BackendLanguage::Cpp,
        ] {
            let failure = firecracker
                .validate_backend_family(language)
                .expect_err("unsupported deployment language must fail readiness");
            assert!(failure.to_string().contains("KY2010"), "{failure}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_refuses_a_complete_firecracker_policy_at_startup() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let driver = directory.path().join("firecracker-driver.exe");
        std::fs::write(&driver, "driver").expect("driver");
        let path = driver.to_string_lossy();
        let refused = parse(&[
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", &path),
        ])
        .expect_err("Windows has no Firecracker host");
        let rendered = refused.to_string();
        assert!(
            rendered.contains("KY2010") && rendered.contains("refused on Windows"),
            "{rendered}"
        );
        assert_eq!(
            parse(&[("handlers.isolation.mode", "process")]).expect("process policy"),
            YonIsolationPolicy::Process
        );
    }

    #[cfg(unix)]
    #[test]
    fn firecracker_policy_is_bounded_and_deny_by_default() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("temporary directory");
        let driver = directory.path().join("driver");
        write_driver(&driver, "#!/bin/sh\nexit 0\n");
        let path = driver.to_string_lossy();
        let policy = parse(&[
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", &path),
            ("handlers.isolation.firecracker.pool", "tenant_a"),
            ("handlers.isolation.firecracker.vcpus", "2"),
            ("handlers.isolation.firecracker.memorymib", "512"),
        ])
        .expect("firecracker policy");
        assert!(policy.firecracker().is_some());

        for (name, value) in [
            ("handlers.isolation.firecracker.pool", "tenant/a"),
            ("handlers.isolation.firecracker.vcpus", "0"),
            ("handlers.isolation.firecracker.vcpus", "33"),
            ("handlers.isolation.firecracker.memorymib", "127"),
            ("handlers.isolation.firecracker.memorymib", "32769"),
            ("handlers.isolation.firecracker.egress", "allow"),
        ] {
            let values = [
                ("handlers.isolation.mode", "firecracker"),
                ("handlers.isolation.firecracker.driver", path.as_ref()),
                (name, value),
            ];
            assert!(is_refused(&values, "bounded policy"));
        }

        fs::set_permissions(&driver, fs::Permissions::from_mode(0o722))
            .expect("unsafe permissions");
        let values = [
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", path.as_ref()),
        ];
        assert!(is_refused(&values, "writable driver"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn firecracker_driver_receives_framed_protocol_and_bounded_policy() {
        use crate::{
            HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
        };
        use yckr_contracts::{HandlerRequest, HttpMethod};

        let directory = tempfile::tempdir().expect("temporary directory");
        let workers = directory.path().join("server/workers");
        fs::create_dir_all(&workers).expect("worker directory");
        let handler = workers.join("example.py");
        fs::write(&handler, "class Handler:\n    pass\n").expect("source");
        let source = HandlerSource::discover(
            directory.path(),
            std::path::Path::new("server/workers/example.py"),
        )
        .expect("handler source");
        let request = HandlerRequest::route(
            String::from("firecracker_test"),
            String::from("/example"),
            HttpMethod::Get,
        );
        let request_bytes =
            crate::handler::frame::HandlerFrame::request(&request).expect("request frame");
        let driver = directory.path().join("firecracker-driver");
        write_driver(&driver, &framed_driver_script(request_bytes.len()));
        let path = driver.to_string_lossy();
        let isolation = parse(&[
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", &path),
            ("handlers.isolation.firecracker.pool", "tenant_a"),
            ("handlers.isolation.firecracker.vcpus", "2"),
            ("handlers.isolation.firecracker.memorymib", "512"),
        ])
        .expect("isolation policy");
        let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation,
            default_timeout: Duration::from_secs(2),
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor");
        let received = supervisor
            .invoke(&source, &request, &HandlerCancellation::default())
            .await
            .expect("driver response");
        assert_eq!(received.status, 200);
        assert_eq!(received.body.expect("body").data, "isolated");
    }

    #[cfg(unix)]
    fn framed_driver_script(request_length: usize) -> String {
        use std::fmt::Write as _;
        use yckr_contracts::{HandlerBody, HandlerBodyEncoding};

        let body = HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: String::from("isolated"),
        };
        let response = yckr_contracts::HandlerResponse::success(
            String::from("firecracker_test"),
            200,
            yckr_contracts::HandlerHeaders::new(),
            body,
        );
        let response_bytes = serde_json::to_vec(&response).expect("response JSON");
        let length = u32::try_from(response_bytes.len()).expect("bounded response");
        let mut prefix = String::new();
        for byte in length.to_be_bytes() {
            write!(prefix, "\\{byte:03o}").expect("write to string");
        }
        format!(
            "#!/bin/sh\n\
             case \"$*\" in\n\
               *\"--protocol handler-v2\"*\"--pool tenant_a\"*\"--vcpus 2\"*\"--memory-mib 512\"*\"--egress deny\"*\"--source server/workers/example.py\"*\"--adapter python.v1\"*) ;;\n\
               *) echo 'invalid driver arguments' >&2; exit 9 ;;\n\
             esac\n\
             [ \"$KYCKR_ISOLATION\" = firecracker ] || exit 10\n\
             [ \"$KYCKR_HANDLER_PROTOCOL\" = 2 ] || exit 11\n\
             dd bs=1 count={} of=/dev/null 2>/dev/null\n\
             printf '{prefix}'\n\
             printf '%s' '{}'\n",
            request_length,
            String::from_utf8(response_bytes).expect("UTF-8 response")
        )
    }

    #[cfg(unix)]
    fn write_gateway_caller(root: &std::path::Path) {
        for (relative, text) in [
            (
                "server/remotes/ReportClient.py",
                "@http_client\nclass ReportClient(Protocol):\n    @gateway({\"command\":[\"python3\",\"server/helpers/report.py\"]})\n    def summarize(self, mode): ...\n",
            ),
            (
                "server/controllers/ReportController.py",
                "@request_route(\"/report\")\n@public\nclass ReportController:\n    report_client: Annotated[ReportClient, needs]\n\n    @get_route\n    def get_report(self, request):\n        return self.report_client.summarize(1)\n",
            ),
            ("server/helpers/report.py", "print(1)\n"),
        ] {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().expect("parent")).expect("directory");
            fs::write(path, text).expect("file");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn firecracker_refuses_a_gateway_caller_at_run_time_without_starting_the_driver() {
        use crate::{
            HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
        };
        use yckr_contracts::{HandlerRequest, HttpMethod};

        let directory = tempfile::tempdir().expect("temporary directory");
        write_gateway_caller(directory.path());
        let source =
            HandlerSource::discover(directory.path(), "server/controllers/ReportController.py")
                .expect("gateway caller");
        let marker = directory.path().join("driver-invoked");
        let driver = directory.path().join("firecracker-driver");
        let script = format!(
            "#!/bin/sh\nprintf invoked > '{}'\nexit 99\n",
            marker.display()
        );
        write_driver(&driver, &script);
        let path = driver.to_string_lossy();
        let isolation = parse(&[
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", &path),
        ])
        .expect("isolation policy");
        let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation,
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor");
        let request = HandlerRequest::route("gateway_firecracker", "/report", HttpMethod::Get);
        let refused = supervisor
            .invoke(&source, &request, &HandlerCancellation::default())
            .await
            .expect_err("gateways need the process backend");
        let rendered = refused.to_string();
        assert!(
            rendered.contains("KY2010") && rendered.contains("Gateways require"),
            "{rendered}"
        );
        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn firecracker_refuses_prepared_sources_without_starting_the_driver() {
        use crate::{
            HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions,
        };
        use yckr_contracts::{HandlerRequest, HttpMethod};

        let directory = tempfile::tempdir().expect("temporary directory");
        let marker = directory.path().join("driver-invoked");
        let driver = directory.path().join("firecracker-driver");
        let script = format!(
            "#!/bin/sh\nprintf invoked > '{}'\nexit 99\n",
            marker.display()
        );
        write_driver(&driver, &script);
        let path = driver.to_string_lossy();
        let isolation = parse(&[
            ("handlers.isolation.mode", "firecracker"),
            ("handlers.isolation.firecracker.driver", &path),
        ])
        .expect("isolation policy");
        let supervisor = HandlerSupervisor::new(HandlerSupervisorOptions {
            isolation,
            ..HandlerSupervisorOptions::default()
        })
        .expect("supervisor");

        let cases = [
            ("server/workers/typescript.ts", "export class Handler {}\n"),
            ("server/workers/php.php", "<?php\nclass Handler {}\n"),
        ];
        for (relative, contents) in cases {
            let source_path = directory.path().join(relative);
            fs::create_dir_all(source_path.parent().expect("route parent")).expect("route");
            fs::write(&source_path, contents).expect("source");
            let source = HandlerSource::discover(directory.path(), relative).expect("discovery");
            let request = HandlerRequest::route(
                format!("firecracker_refusal_{}", source.language().name()),
                "/unsupported",
                HttpMethod::Get,
            );
            let failure = supervisor
                .invoke(&source, &request, &HandlerCancellation::default())
                .await
                .expect_err("prepared source must be refused");
            assert!(failure.to_string().contains("KY2010"), "{failure}");
            assert!(
                !marker.exists(),
                "Firecracker driver was invoked for {relative}"
            );
        }
    }
}
