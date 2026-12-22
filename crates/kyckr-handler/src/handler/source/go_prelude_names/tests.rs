#![allow(clippy::expect_used)]

use super::super::{GoHandler, HandlerSource};
use super::GoReservedNames;
use std::path::Path;

struct GoPreludeProject;

impl GoPreludeProject {
    const DOCS: &'static str = include_str!("../../../../../../docs/BACKEND_ANNOTATIONS.md");
    const DOCS_TITLE: &'static str = "### Names that KYCKR's Go code already uses";
    const CONTROLLER_PATH: &'static str = "server/controllers/OrdersController.go";
    const CONTROLLER: &'static str = "// @RequestRoute(\"/orders\")\n// @Public\ntype OrdersController struct{}\n\n// @GetRoute\nfunc (controller *OrdersController) GetOrders() string {\n\treturn \"ok\"\n}\n";
    const ERROR_HANDLER: &'static str = "\n// @ErrorHandler\ntype OrdersErrorHandler struct{}\n\n// @HandlesError\nfunc (handler *OrdersErrorHandler) SignInNeeded(failure *NotSignedIn) string {\n\treturn failure.Reference\n}\n";
    const EVENT_SERVICE: &'static str = "\n// @Service()\n// @NeedsAll()\ntype OrdersService struct {\n\tevents *ApplicationEventPublisher\n}\n";
    const TEST_PATH: &'static str = "server/tests/OrdersTest.go";
    const TEST: &'static str = "// @Test(OrdersTestSetup, {\"partition\":\"tests\"})\ntype OrdersTest struct {\n\tbehaviors *BehaviorContext\n}\n\nfunc (test *OrdersTest) TestOrders() {\n\tAssert.IsTrue(true)\n}\n";
    const SETUP_PATH: &'static str = "server/tests/OrdersTestSetup.go";
    const SETUP: &'static str = "// @TestSetup\ntype OrdersTestSetup struct{}\n\nfunc (OrdersTestSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {\n\treturn NewBehaviorConfiguration(), nil\n}\n";
    const KEYWORDS: [&'static str; 4] = ["type ", "func ", "var ", "const "];
    const OWN_NAMES: [&'static str; 5] = [
        "Handler",
        "OrdersController",
        "OrdersErrorHandler",
        "OrdersService",
        "OrdersTest",
    ];

    fn lowered(path: &str, source: &str) -> String {
        crate::yon::lower_with_routes(Path::new(path), source, None)
            .expect("lowered")
            .expect("annotated")
            .source
    }

    fn declared(source: &str) -> Vec<String> {
        let code = yckr_core::source_mask::masked_source(Path::new("prelude.go"), source)
            .expect("Go source");
        let mut names = Vec::new();
        let mut in_group = false;
        for line in code.lines() {
            let declaration = if in_group {
                line.strip_prefix('\t')
            } else {
                Self::KEYWORDS
                    .iter()
                    .find_map(|keyword| line.strip_prefix(keyword))
            };
            in_group = line.trim_end() != ")"
                && (in_group || declaration.is_some_and(|rest| rest.trim_end() == "("));
            names.extend(declaration.into_iter().flat_map(Self::names));
        }
        for declared in yckr_core::go_source::types(&code) {
            assert!(names.contains(&declared.name), "{}", declared.name);
        }
        names
    }

    fn names(declaration: &str) -> Vec<String> {
        declaration
            .split(['=', '(', '[', '{'])
            .take(1)
            .flat_map(|names| names.split(','))
            .map(|name| {
                name.trim_start_matches(' ')
                    .chars()
                    .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
                    .collect::<String>()
            })
            .filter(|name| !name.is_empty())
            .collect()
    }

    fn assert_all_reserved(source: &str, expected: &str) {
        let declared = Self::declared(source);
        assert!(declared.iter().any(|name| name == expected), "{declared:?}");
        let missing = declared
            .iter()
            .filter(|name| !Self::OWN_NAMES.contains(&name.as_str()))
            .filter(|name| GoReservedNames::reserved_as(name).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "add these names to GoReservedNames and to docs/BACKEND_ANNOTATIONS.md: {missing:?}"
        );
    }

    fn refusal(relative: &str, contents: &str, entry: &str, entry_source: &str) -> String {
        let root = tempfile::tempdir().expect("project");
        let files = [
            (relative, contents),
            (entry, entry_source),
            (Self::SETUP_PATH, Self::SETUP),
        ];
        for (path, text) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
            std::fs::write(file, text).expect("source");
        }
        HandlerSource::discover(root.path(), entry)
            .expect_err("the name is reserved")
            .to_string()
    }

    fn assert_refused(relative: &str, name: &str, contents: &str) {
        let refusal = Self::refusal(relative, contents, Self::CONTROLLER_PATH, Self::CONTROLLER);
        assert!(refusal.contains("KY1380"), "{refusal}");
        assert!(
            refusal.contains(&format!("'{name}' in '{relative}'")),
            "{refusal}"
        );
    }
}

#[test]
fn every_name_of_the_go_prelude_is_reserved() {
    GoPreludeProject::assert_all_reserved(GoHandler::PRELUDE, "JobProgress");
}

#[test]
fn every_name_of_the_built_in_go_errors_is_reserved() {
    let source = format!(
        "{}{}",
        GoPreludeProject::CONTROLLER,
        GoPreludeProject::ERROR_HANDLER
    );
    let program = GoPreludeProject::lowered(GoPreludeProject::CONTROLLER_PATH, &source);
    GoPreludeProject::assert_all_reserved(&program, "UnexpectedError");
}

#[test]
fn every_name_of_the_go_events_is_reserved() {
    let source = format!(
        "{}{}",
        GoPreludeProject::CONTROLLER,
        GoPreludeProject::EVENT_SERVICE
    );
    let program = GoPreludeProject::lowered(GoPreludeProject::CONTROLLER_PATH, &source);
    GoPreludeProject::assert_all_reserved(&program, "ApplicationEventPublisher");
}

#[test]
fn every_name_of_the_go_test_build_is_reserved() {
    let program = GoPreludeProject::lowered(GoPreludeProject::TEST_PATH, GoPreludeProject::TEST);
    GoPreludeProject::assert_all_reserved(&program, "Assert");
    GoPreludeProject::assert_all_reserved(&program, "BehaviorContext");
}

#[test]
fn the_docs_page_lists_every_reserved_go_name() {
    let section = GoPreludeProject::DOCS
        .split_once(GoPreludeProject::DOCS_TITLE)
        .and_then(|(_, rest)| rest.split_once("\n## "))
        .map(|(section, _)| section)
        .expect("the docs section");
    let words = GoReservedNames::NAMES
        .iter()
        .chain(&GoReservedNames::PREFIXES);
    for word in words {
        assert!(section.contains(&format!("`{word}`")), "{word}");
    }
}

#[test]
fn a_shared_go_type_with_a_reserved_name_is_refused_for_each_name() {
    for name in GoReservedNames::NAMES {
        let relative = format!("server/shared/{name}.go");
        GoPreludeProject::assert_refused(&relative, name, &format!("type {name} struct{{}}\n"));
    }
}

#[test]
fn a_shared_go_type_with_a_reserved_start_is_refused() {
    for prefix in GoReservedNames::PREFIXES {
        let name = format!("{prefix}Report");
        let relative = format!("server/shared/reports/{name}.go");
        GoPreludeProject::assert_refused(&relative, &name, &format!("type {name} struct{{}}\n"));
    }
}

#[test]
fn a_reserved_name_is_refused_in_a_model() {
    GoPreludeProject::assert_refused(
        "server/models/UnexpectedError.go",
        "UnexpectedError",
        "type UnexpectedError struct {\n\tCode int `json:\"code\"`\n}\n",
    );
}

#[test]
fn the_test_reader_finds_every_kind_of_top_level_name() {
    let source = "type Order struct {\n\tName string\n}\n\nfunc Total[T any](left, right T) int {\n\tvar inner = 1\n\treturn inner\n}\n\nfunc (order Order) Skipped() {}\n\nvar first, second = 1, 2\n\nconst (\n\tThird = iota\n\tFourth\n)\n\nvar fifth map[string]int\n";
    assert_eq!(
        GoPreludeProject::declared(source),
        [
            "Order", "Total", "first", "second", "Third", "Fourth", "fifth"
        ]
    );
}

#[test]
fn a_test_build_refuses_a_reserved_name_with_the_same_error_as_a_handler_build() {
    let relative = "server/shared/UnexpectedError.go";
    let contents = "type UnexpectedError struct{}\n";
    let served = GoPreludeProject::refusal(
        relative,
        contents,
        GoPreludeProject::CONTROLLER_PATH,
        GoPreludeProject::CONTROLLER,
    );
    let tested = GoPreludeProject::refusal(
        relative,
        contents,
        GoPreludeProject::TEST_PATH,
        GoPreludeProject::TEST,
    );
    assert_eq!(served, tested);
}

#[test]
fn a_name_that_only_looks_like_a_reserved_one_is_free() {
    for name in ["Yonder", "BehavioralReport", "UnexpectedFailure", "relay"] {
        assert_eq!(GoReservedNames::reserved_as(name), None, "{name}");
    }
}
