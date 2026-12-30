#[path = "repository_policy/annotation_rule_copy.rs"]
mod annotation_rule_copy;
#[path = "repository_policy/cache_names.rs"]
mod cache_names;
#[path = "repository_policy/ci_scripts.rs"]
mod ci_scripts;
#[path = "repository_policy/dispatch_paths.rs"]
mod dispatch_paths;
#[path = "repository_policy/documented_codes.rs"]
mod documented_codes;
#[path = "repository_policy/helper_file_names.rs"]
mod helper_file_names;
#[path = "repository_policy/repository_files.rs"]
mod repository_files;
#[path = "repository_policy/server_method.rs"]
mod server_method;

use annotation_rule_copy::AnnotationRuleCopy;
use cache_names::CacheNames;
use ci_scripts::CiScripts;
use dispatch_paths::DispatchPaths;
use documented_codes::DocumentedCodes;
use helper_file_names::HelperFileNames;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct RepositoryPolicy;

impl RepositoryPolicy {
    const API_FOLDER: &'static str = "api";
    const README_FILE: &'static str = "README.md";
    const YCKR_CONTRACTS: &'static str = "https://github.com/d31ma/YCKR/tree/develop/api";
    const OLD_SITE_ZIP_NAMES: [&'static str; 4] = [
        "tachyon-site-$",
        "tachyon-site-*",
        "tachyon-site-<",
        "tachyon-site\n",
    ];
    const SITE_DEPLOY_WORKFLOW: &'static str = ".github/workflows/site-deploy.yml";
    const SITE_DEPLOY_CONFIG: &'static str = ".github/site-deploy.json";
    const PUBLISH_WORKFLOW: &'static str = ".github/workflows/publish.yml";
    const KYCKR_RELEASE_BUILD: &'static str = "-p kyckr-cli --bin kyckr --features shipped";
    const NAMES_THE_RELEASE_NO_LONGER_SHIPS: [&'static str; 6] = [
        "SITE_ASSET_PREFIX",
        "asset: ty-",
        "tachyon-*.tar.gz",
        "install.sh",
        "install.ps1",
        "lifecycle-drill",
    ];
    const RELEASE_GUIDE: &'static str = "docs/RELEASE_ENGINEERING.md";
    const DRILL_SCRIPT: &'static str = "lifecycle-drill";
    const LOCAL_START: &'static str = "yckr --kw --k start";
    const GUIDES_THAT_NAME_THE_SERVER: [&'static str; 7] = [
        "docs/APPLICATION_CONFIGURATION.md",
        "docs/BEHAVIOR_ANNOTATIONS.md",
        "docs/CLIENT_RUNTIME_MIGRATION.md",
        "docs/RELEASE_ENGINEERING.md",
        "docs/SECURITY_REVIEW_PACKAGE.md",
        "docs/SERVER_GUIDE.md",
        "docs/THREAT_MODEL.md",
    ];
    const CHECKED_FOLDERS: [&'static str; 3] = [".github/workflows", "scripts", "docs"];
    const PACKAGE_FILE: &'static str = "package.json";
    const WORKFLOW_FOLDER: &'static str = ".github/workflows";
    const SCRIPT_FOLDER: &'static str = "scripts";
    const CI_SCRIPT_FOLDER: &'static str = "scripts/ci";
    const SCRIPT_FOLDERS: [&'static str; 2] = ["scripts/", "website/scripts/"];
    const SCRIPT_ENDINGS: [&'static str; 5] = [".mjs", ".js", ".sh", ".ps1", ".py"];
    const TOKEN_EDGES: [char; 7] = ['"', '\'', '`', ';', '(', ')', ','];
    const BUN_RUN: &'static str = "bun run ";
    const SERVER_CRATE: &'static str = "crates/kyckr/src";
    const CI_WORKFLOW: &'static str = ".github/workflows/rust-ci.yml";
    const CLI_MANIFEST: &'static str = "crates/kyckr-cli/Cargo.toml";
    const SHIPPED_BUILD: &'static str =
        "build --release --locked -p kyckr-cli --bin kyckr --features shipped";
    const TEST_PACKAGE_VARIABLES: [&'static str; 2] = ["CARGO_PKG_", "CARGO_MANIFEST_"];
    const RELEASE_BUILD_SCRIPT: &'static str = "test:release-build";
    const TYPESCRIPT_INSTALL: &'static str = "npm install --no-save typescript@";
    const TEST_COMMANDS: [&'static str; 3] = [" test ", "nextest", "llvm-cov"];
    const ENGINE_SCOPES: [&'static str; 2] = ["--workspace", "-p kyckr "];
    const JOBS_TESTING_THE_ENGINE: [&'static str; 3] = ["coverage", "native", "sanitizers"];
    const SHIPPED_CHECKS: [&'static str; 3] = [
        "run: cargo nextest run --workspace --all-targets --features shipped --locked --no-tests=fail\n",
        "run: cargo clippy --workspace --all-targets --features shipped --locked -- -D warnings\n",
        "if: runner.os == 'Linux'\n        run: cargo nextest run --workspace --all-targets --all-features --locked --no-tests=fail\n",
    ];
    const RUST_ENDING: &'static str = "rs";
    const RUST_TEST_ENDING: &'static str = "_tests.rs";

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn release_build() -> Result<Output, std::io::Error> {
        let mut build = Command::new(env!("CARGO"));
        build
            .args(Self::SHIPPED_BUILD.split_whitespace())
            .current_dir(Self::repository_root());
        for name in Self::test_package_variables() {
            build.env_remove(name);
        }
        build.output()
    }

    fn test_package_variables() -> Vec<String> {
        std::env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| Self::describes_the_test_package(name))
            .collect()
    }

    fn describes_the_test_package(name: &str) -> bool {
        Self::TEST_PACKAGE_VARIABLES
            .iter()
            .any(|start| name.starts_with(start))
    }

    fn api_folder() -> PathBuf {
        Self::repository_root().join(Self::API_FOLDER)
    }

    fn entry_names(folder: &Path) -> Result<BTreeSet<String>, std::io::Error> {
        let mut names = BTreeSet::new();
        for entry in fs::read_dir(folder)? {
            names.insert(entry?.file_name().to_string_lossy().into_owned());
        }
        Ok(names)
    }

    fn text_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error> {
        for entry in fs::read_dir(folder)? {
            Self::add_text_file(entry?.path(), files)?;
        }
        Ok(())
    }

    fn add_text_file(path: PathBuf, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error> {
        if path.is_dir() {
            return Self::text_files(&path, files);
        }
        files.push(path);
        Ok(())
    }

    fn checked_files() -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Vec::new();
        for folder in Self::CHECKED_FOLDERS {
            Self::text_files(&Self::repository_root().join(folder), &mut files)?;
        }
        Ok(files)
    }

    fn old_zip_name_in(path: &Path) -> Option<&'static str> {
        let text = fs::read_to_string(path).ok()?;
        let text = text.replace("tachyon-site\r\n", "tachyon-site\n");
        Self::OLD_SITE_ZIP_NAMES
            .into_iter()
            .find(|name| text.contains(name))
    }

    fn readme_only() -> BTreeSet<String> {
        BTreeSet::from([String::from(Self::README_FILE)])
    }

    fn workflow_text(workflow: &str) -> Result<String, std::io::Error> {
        fs::read_to_string(Self::repository_root().join(workflow))
    }

    fn package_scripts() -> Result<serde_json::Map<String, serde_json::Value>, std::io::Error> {
        let text = fs::read_to_string(Self::repository_root().join(Self::PACKAGE_FILE))?;
        let package: serde_json::Value = serde_json::from_str(&text)?;
        Ok(package["scripts"].as_object().cloned().unwrap_or_default())
    }

    fn workflow_files() -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Vec::new();
        Self::text_files(
            &Self::repository_root().join(Self::WORKFLOW_FOLDER),
            &mut files,
        )?;
        Ok(files)
    }

    fn is_job_header(line: &str) -> bool {
        line.strip_prefix("  ")
            .is_some_and(|rest| rest.ends_with(':') && !rest.starts_with([' ', '#']))
    }

    fn jobs_in(workflow: &str) -> Vec<(String, String)> {
        let mut jobs: Vec<(String, String)> = Vec::new();
        for line in workflow.lines().skip_while(|line| *line != "jobs:") {
            Self::add_job_line(&mut jobs, line);
        }
        jobs
    }

    fn add_job_line(jobs: &mut Vec<(String, String)>, line: &str) {
        if Self::is_job_header(line) {
            let name = line.trim().trim_end_matches(':');
            jobs.push((name.to_owned(), String::new()));
        } else if let Some((_, body)) = jobs.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }

    fn tests_the_engine(step: &str) -> bool {
        let names_one_of = |words: &[&str]| words.iter().any(|word| step.contains(word));
        step.contains("cargo")
            && names_one_of(&Self::TEST_COMMANDS)
            && names_one_of(&Self::ENGINE_SCOPES)
    }

    fn installs_typescript_before_tests(job: &str) -> Option<bool> {
        let steps: Vec<&str> = job.split("\n      - ").collect();
        let first_test = steps.iter().position(|step| Self::tests_the_engine(step))?;
        let installed = steps[..first_test]
            .iter()
            .any(|step| step.contains(Self::TYPESCRIPT_INSTALL));
        Some(installed)
    }

    fn dispatch_paths() -> Result<DispatchPaths, std::io::Error> {
        let mut files = Vec::new();
        Self::text_files(
            &Self::repository_root().join(Self::SERVER_CRATE),
            &mut files,
        )?;
        let sources = files
            .iter()
            .filter(|path| Self::is_production_rust(path))
            .map(fs::read_to_string)
            .collect::<Result<Vec<String>, std::io::Error>>()?;
        Ok(DispatchPaths::in_sources(&sources))
    }

    fn is_production_rust(path: &Path) -> bool {
        let is_rust = path
            .extension()
            .is_some_and(|ending| ending == Self::RUST_ENDING);
        is_rust && !path.to_string_lossy().ends_with(Self::RUST_TEST_ENDING)
    }

    fn unguarded_in(source: &str) -> Vec<String> {
        DispatchPaths::in_sources(&[source.to_owned()]).unguarded()
    }

    fn script_paths_in(text: &str) -> Vec<String> {
        text.split_whitespace()
            .map(|token| token.trim_matches(Self::TOKEN_EDGES.as_slice()))
            .filter(|token| Self::is_script_path(token))
            .map(String::from)
            .collect()
    }

    fn is_script_path(token: &str) -> bool {
        let in_folder = Self::SCRIPT_FOLDERS
            .iter()
            .any(|folder| token.starts_with(folder));
        let has_ending = Self::SCRIPT_ENDINGS
            .iter()
            .any(|ending| token.ends_with(ending));
        in_folder && has_ending
    }

    fn missing_script_files(text: &str) -> Vec<String> {
        Self::script_paths_in(text)
            .into_iter()
            .filter(|path| !Self::repository_root().join(path).is_file())
            .collect()
    }

    fn bun_run_names(text: &str) -> Vec<String> {
        text.split(Self::BUN_RUN)
            .skip(1)
            .filter_map(|rest| rest.split_whitespace().next())
            .map(|name| name.trim_matches(Self::TOKEN_EDGES.as_slice()).to_string())
            .collect()
    }
}

#[test]
fn the_api_folder_holds_only_its_readme() -> Result<(), std::io::Error> {
    let names = RepositoryPolicy::entry_names(&RepositoryPolicy::api_folder())?;
    assert_eq!(names, RepositoryPolicy::readme_only());
    Ok(())
}

#[test]
fn the_api_readme_points_at_the_yckr_contracts() -> Result<(), std::io::Error> {
    let readme =
        fs::read_to_string(RepositoryPolicy::api_folder().join(RepositoryPolicy::README_FILE))?;
    assert!(
        readme.contains(RepositoryPolicy::YCKR_CONTRACTS),
        "api/README.md must link {}",
        RepositoryPolicy::YCKR_CONTRACTS
    );
    Ok(())
}

#[test]
fn the_repository_has_no_site_deploy_workflow() {
    let path = RepositoryPolicy::repository_root().join(RepositoryPolicy::SITE_DEPLOY_WORKFLOW);
    assert!(!path.exists(), "KWYCKR owns the site deploy workflow");
}

#[test]
fn the_repository_has_no_site_deploy_config() {
    let path = RepositoryPolicy::repository_root().join(RepositoryPolicy::SITE_DEPLOY_CONFIG);
    assert!(!path.exists(), "KWYCKR owns the site deploy config");
}

#[test]
fn the_publish_workflow_builds_kyckr_with_the_shipped_features() -> Result<(), std::io::Error> {
    let text = RepositoryPolicy::workflow_text(RepositoryPolicy::PUBLISH_WORKFLOW)?;
    assert!(
        text.contains(RepositoryPolicy::KYCKR_RELEASE_BUILD),
        "{} must build kyckr with {}",
        RepositoryPolicy::PUBLISH_WORKFLOW,
        RepositoryPolicy::KYCKR_RELEASE_BUILD
    );
    Ok(())
}

#[test]
fn the_publish_workflow_names_nothing_that_the_release_no_longer_ships()
-> Result<(), std::io::Error> {
    let text = RepositoryPolicy::workflow_text(RepositoryPolicy::PUBLISH_WORKFLOW)?;
    for name in RepositoryPolicy::NAMES_THE_RELEASE_NO_LONGER_SHIPS {
        assert!(
            !text.contains(name),
            "{} still names {name}",
            RepositoryPolicy::PUBLISH_WORKFLOW
        );
    }
    Ok(())
}

#[test]
fn the_rust_workflow_has_no_cache_with_an_old_name() -> Result<(), std::io::Error> {
    let text = RepositoryPolicy::workflow_text(RepositoryPolicy::CI_WORKFLOW)?;
    assert_eq!(CacheNames::old_in(&text), Vec::<&str>::new());
    Ok(())
}

#[test]
fn every_ci_script_has_a_user() -> Result<(), std::io::Error> {
    let root = RepositoryPolicy::repository_root();
    let mut files = RepositoryPolicy::workflow_files()?;
    RepositoryPolicy::text_files(&root.join(RepositoryPolicy::SCRIPT_FOLDER), &mut files)?;
    files.push(root.join(RepositoryPolicy::PACKAGE_FILE));
    let scripts = CiScripts::read(&files)?;
    assert_eq!(
        scripts.without_a_user(&root.join(RepositoryPolicy::CI_SCRIPT_FOLDER)),
        Vec::<&Path>::new()
    );
    Ok(())
}

#[test]
fn no_workflow_script_or_doc_names_the_old_site_zip() -> Result<(), std::io::Error> {
    for path in RepositoryPolicy::checked_files()? {
        let found = RepositoryPolicy::old_zip_name_in(&path);
        assert_eq!(
            found,
            None,
            "{} still names the old site zip",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn the_release_guide_describes_no_drill_that_this_repository_does_not_have()
-> Result<(), std::io::Error> {
    let guide = RepositoryPolicy::repository_root().join(RepositoryPolicy::RELEASE_GUIDE);
    let text = fs::read_to_string(guide)?;
    assert!(
        !text.contains(RepositoryPolicy::DRILL_SCRIPT),
        "{} names {}, but this repository has no such script",
        RepositoryPolicy::RELEASE_GUIDE,
        RepositoryPolicy::DRILL_SCRIPT
    );
    Ok(())
}

#[test]
fn no_guide_names_the_local_start_command_as_the_server() -> Result<(), std::io::Error> {
    for guide in RepositoryPolicy::GUIDES_THAT_NAME_THE_SERVER {
        let text = fs::read_to_string(RepositoryPolicy::repository_root().join(guide))?;
        assert!(
            !text.contains(RepositoryPolicy::LOCAL_START),
            "{guide} names {}; it is for local runs only, so name yckr --k serve or yckr --kw start",
            RepositoryPolicy::LOCAL_START
        );
    }
    Ok(())
}

#[test]
fn every_package_script_names_only_script_files_that_exist() -> Result<(), std::io::Error> {
    for (name, command) in RepositoryPolicy::package_scripts()? {
        let missing = RepositoryPolicy::missing_script_files(command.as_str().unwrap_or_default());
        assert!(
            missing.is_empty(),
            "package.json script {name} names missing files {missing:?}"
        );
    }
    Ok(())
}

#[test]
fn every_workflow_names_only_script_files_that_exist() -> Result<(), std::io::Error> {
    for path in RepositoryPolicy::workflow_files()? {
        let missing = RepositoryPolicy::missing_script_files(&fs::read_to_string(&path)?);
        assert!(
            missing.is_empty(),
            "{} names missing files {missing:?}",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn every_workflow_runs_only_package_scripts_that_exist() -> Result<(), std::io::Error> {
    let scripts = RepositoryPolicy::package_scripts()?;
    for path in RepositoryPolicy::workflow_files()? {
        let names = RepositoryPolicy::bun_run_names(&fs::read_to_string(&path)?);
        let missing: Vec<String> = names
            .into_iter()
            .filter(|name| !scripts.contains_key(name))
            .collect();
        assert!(
            missing.is_empty(),
            "{} runs missing package scripts {missing:?}",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn the_script_check_finds_a_missing_file_and_skips_other_words() {
    let text =
        "node scripts/no-such-file.mjs --flag \"website/scripts/also-missing.sh\"; docs/a.md";
    assert_eq!(
        RepositoryPolicy::missing_script_files(text),
        vec![
            String::from("scripts/no-such-file.mjs"),
            String::from("website/scripts/also-missing.sh")
        ]
    );
}

#[test]
fn the_bun_run_check_reads_each_script_name() {
    let text = "run: bun run test:one\n  bun run \"test:two\" --flag";
    assert_eq!(
        RepositoryPolicy::bun_run_names(text),
        vec![String::from("test:one"), String::from("test:two")]
    );
}

#[test]
fn every_dispatch_path_reaches_the_route_guard_or_is_declared_public() -> Result<(), std::io::Error>
{
    let unguarded = RepositoryPolicy::dispatch_paths()?.unguarded();
    assert!(
        unguarded.is_empty(),
        "these paths reach a handler without `RouteGuard` first and are not declared public:\n{}",
        unguarded.join("\n")
    );
    Ok(())
}

#[test]
fn every_path_declared_public_still_calls_a_handler() -> Result<(), std::io::Error> {
    let stale = RepositoryPolicy::dispatch_paths()?.stale_declarations();
    assert!(
        stale.is_empty(),
        "remove these from DECLARED_PUBLIC: {stale:?}"
    );
    Ok(())
}

#[test]
fn every_route_guard_answer_comes_from_the_access_verdict() -> Result<(), std::io::Error> {
    let paths = RepositoryPolicy::dispatch_paths()?;
    let questions = [
        ("RouteGuard::refusal", "AccessVerdict::of("),
        ("RouteGuard::admission", "AccessVerdict::of("),
        ("TopicStream::refusal", "RouteGuard::refusal("),
    ];
    for (guard, question) in questions {
        assert!(
            paths.asks(guard, question),
            "`{guard}` no longer asks `{question}`"
        );
    }
    Ok(())
}

#[test]
fn only_the_dispatcher_opens_public_files_and_framework_paths() -> Result<(), std::io::Error> {
    let paths = RepositoryPolicy::dispatch_paths()?;
    let owners = [
        (".serve_unrouted(", "Dispatch::serve_found"),
        (".files.oneshot(", "Dispatch::serve_unrouted"),
        ("strip_prefix(TopicPaths::ENDPOINT", "Dispatch::serve_path"),
        ("FrameworkPaths::is_endpoint(", "Dispatch::framework_answer"),
        (".fallback(", "Dispatch::routed"),
    ];
    for (call, owner) in owners {
        assert_eq!(
            paths.methods_with(call),
            [owner],
            "`{call}` has new callers"
        );
    }
    assert_eq!(
        paths.methods_with("RouteInvocation::new("),
        Vec::<String>::new(),
        "the command line call of a route has no guard, so the server must not use it"
    );
    Ok(())
}

#[test]
fn the_dispatch_check_finds_a_path_without_a_guard() {
    let source = "impl Dispatch {
    async fn handle(&self) -> Answer {
        self.serve().await
    }

    async fn serve(&self) -> Answer {
        self.supervisor
            .invoke(&request)
            .await
    }
}
";
    assert_eq!(
        RepositoryPolicy::unguarded_in(source),
        ["Dispatch::handle -> Dispatch::serve"]
    );
}

#[test]
fn the_dispatch_check_accepts_a_path_with_a_guard_first() {
    let source = "impl Dispatch {
    async fn handle(&self) -> Answer {
        let refusal = RouteGuard::refusal(self).await;
        refusal.unwrap_or(self.serve().await)
    }

    async fn serve(&self) -> Answer {
        self.supervisor.invoke(&request).await
    }
}
";
    assert_eq!(RepositoryPolicy::unguarded_in(source), Vec::<String>::new());
}

#[test]
fn the_dispatch_check_refuses_a_guard_that_comes_after_the_call() {
    let source = "impl Dispatch {
    async fn handle(&self) -> Answer {
        let answer = self.supervisor.invoke(&request).await;
        RouteGuard::refusal(self).await.unwrap_or(answer)
    }
}
";
    assert_eq!(RepositoryPolicy::unguarded_in(source), ["Dispatch::handle"]);
}

#[test]
fn the_dispatch_check_finds_a_second_caller_in_another_type() {
    let source = "impl Dispatch {
    async fn handle(&self) -> Answer {
        let refusal = RouteGuard::refusal(self).await;
        refusal.unwrap_or(self.serve().await)
    }

    pub(crate) async fn serve(&self) -> Answer {
        self.supervisor.invoke(&request).await
    }
}

impl Shortcut {
    async fn answer(state: &Dispatch) -> Answer {
        state.serve().await
    }
}
";
    assert_eq!(
        RepositoryPolicy::unguarded_in(source),
        ["Shortcut::answer -> Dispatch::serve"]
    );
}

#[test]
fn the_local_gate_and_ci_build_the_shipped_binary() -> Result<(), std::io::Error> {
    let scripts = RepositoryPolicy::package_scripts()?;
    let workflow = RepositoryPolicy::workflow_text(RepositoryPolicy::CI_WORKFLOW)?;
    let local = format!("cargo {}", RepositoryPolicy::SHIPPED_BUILD);
    let audited = format!("cargo auditable {}\n", RepositoryPolicy::SHIPPED_BUILD);
    assert_eq!(
        scripts
            .get(RepositoryPolicy::RELEASE_BUILD_SCRIPT)
            .and_then(serde_json::Value::as_str),
        Some(local.as_str())
    );
    assert!(
        workflow.contains(&audited),
        "rust-ci.yml audits another build"
    );
    Ok(())
}

#[test]
fn the_shipped_binary_builds_in_release_mode() -> Result<(), std::io::Error> {
    let build = RepositoryPolicy::release_build()?;
    assert!(
        build.status.success(),
        "cargo {} failed:\n{}",
        RepositoryPolicy::SHIPPED_BUILD,
        String::from_utf8_lossy(&build.stderr)
    );
    Ok(())
}

#[test]
fn ci_tests_the_shipped_feature_set() -> Result<(), std::io::Error> {
    let workflow = RepositoryPolicy::workflow_text(RepositoryPolicy::CI_WORKFLOW)?;
    let manifest = fs::read_to_string(
        RepositoryPolicy::repository_root().join(RepositoryPolicy::CLI_MANIFEST),
    )?;
    let missing: Vec<&str> = RepositoryPolicy::SHIPPED_CHECKS
        .into_iter()
        .filter(|check| !workflow.contains(check))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
    assert!(manifest.contains("shipped = [\"storage-all\"]"));
    Ok(())
}

#[test]
fn every_job_testing_the_engine_installs_typescript_first() -> Result<(), std::io::Error> {
    let workflow = RepositoryPolicy::workflow_text(RepositoryPolicy::CI_WORKFLOW)?;
    let found: BTreeSet<(String, bool)> = RepositoryPolicy::jobs_in(&workflow)
        .into_iter()
        .filter_map(|(name, body)| {
            RepositoryPolicy::installs_typescript_before_tests(&body).map(|first| (name, first))
        })
        .collect();
    let wanted = RepositoryPolicy::JOBS_TESTING_THE_ENGINE.map(|name| (name.to_owned(), true));
    assert_eq!(found, BTreeSet::from(wanted));
    Ok(())
}

#[test]
fn every_ky_code_in_the_guides_is_raised_by_this_engine() {
    let root = RepositoryPolicy::repository_root();
    let unknown = DocumentedCodes::never_raised(&root, &DocumentedCodes::guides());
    assert_eq!(unknown, Vec::<String>::new());
}

#[test]
fn every_ky_code_in_the_site_content_is_raised_by_this_engine() {
    let root = RepositoryPolicy::repository_root();
    let site_files = DocumentedCodes::site_files(&root);
    assert!(!site_files.is_empty());
    let unknown = DocumentedCodes::never_raised(&root, &site_files);
    assert_eq!(unknown, Vec::<String>::new());
}

#[test]
fn the_language_helper_files_hold_no_retired_product_word() -> Result<(), std::io::Error> {
    let root = RepositoryPolicy::repository_root();
    assert!(!HelperFileNames::files(&root)?.is_empty());
    assert_eq!(
        HelperFileNames::with_retired_word(&root)?,
        Vec::<PathBuf>::new()
    );
    Ok(())
}

#[test]
fn the_site_copy_of_the_annotation_rules_is_the_pinned_table()
-> Result<(), Box<dyn std::error::Error>> {
    let root = RepositoryPolicy::repository_root();
    assert_eq!(
        AnnotationRuleCopy::committed(&root)?,
        AnnotationRuleCopy::pinned(),
        "write website/scripts/annotation-rule-table.json again with RuleTableSource.write and the pinned commit"
    );
    Ok(())
}
