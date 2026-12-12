#![allow(clippy::expect_used)]

use kyckr::HandlerSource;
use std::path::Path;

struct RenamedProject;

impl RenamedProject {
    const ORDERS_JAVASCRIPT: &'static str = "server/controllers/OrdersController.js";
    const ORDERS_PYTHON: &'static str = "server/controllers/OrdersController.py";
    const ORDERS_RUST: &'static str = "server/controllers/OrdersController.rs";
    const ORDERS_JAVA: &'static str = "server/controllers/OrdersController.java";
    const ORDERS_CSHARP: &'static str = "server/controllers/OrdersController.cs";
    const ORDERS_SERVICE: &'static str = "server/services/OrdersService.js";
    const MIGRATION: &'static str = "yckr --kw migrate fix --write";

    fn create(files: &[(&str, &str)]) -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        for (relative, source) in files {
            Self::write(project.path(), relative, source);
        }
        project
    }

    fn write(root: &Path, relative: &str, source: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("source folder")).expect("source folder");
        std::fs::write(path, source).expect("source file");
    }

    fn refusal(entry: &str, source: &str) -> String {
        let project = Self::create(&[(entry, source)]);
        let failure = HandlerSource::discover(project.path(), entry).expect_err(source);
        failure
            .diagnostics()
            .first()
            .map(|diagnostic| diagnostic.message.clone())
            .expect("the refusal has a diagnostic")
    }

    fn discovered(entry: &str, files: &[(&str, &str)]) {
        let project = Self::create(files);
        HandlerSource::discover(project.path(), entry)
            .unwrap_or_else(|failure| panic!("{entry}: {failure}"));
    }

    fn current_names_are_discovered(class_markers: &str) {
        let controller = format!(
            "@RequestRoute(\"/orders\")\n@Public\n{class_markers}class OrdersController {{\n@Needs\nordersService;\n@GetRoute\ngetOrders() {{ return {{}}; }}\n}}\n"
        );
        Self::discovered(
            Self::ORDERS_JAVASCRIPT,
            &[
                (Self::ORDERS_JAVASCRIPT, &controller),
                (Self::ORDERS_SERVICE, "@Service()\nclass OrdersService {}\n"),
            ],
        );
    }
}

#[test]
fn every_spelling_of_an_old_name_finds_the_new_name() {
    for (entry, source, expected) in [
        (
            RenamedProject::ORDERS_JAVASCRIPT,
            "class OrdersController {\n@Autowired\nstore;\n}\n",
            "'Autowired' was renamed to Needs",
        ),
        (
            RenamedProject::ORDERS_PYTHON,
            "@autowired\nclass OrdersController:\n    pass\n",
            "'autowired' was renamed to needs",
        ),
        (
            RenamedProject::ORDERS_RUST,
            "pub struct OrdersController {\n    #[yon::autowired]\n    store: Store,\n}\n",
            "'autowired' was renamed to needs",
        ),
        (
            RenamedProject::ORDERS_RUST,
            "pub struct OrdersController {\n    #[tac::Autowired]\n    store: Store,\n}\n",
            "'Autowired' was renamed to Needs",
        ),
        (
            RenamedProject::ORDERS_PYTHON,
            "@required_args_constructor\nclass OrdersController:\n    pass\n",
            "'required_args_constructor' was renamed to needs_all",
        ),
    ] {
        let message = RenamedProject::refusal(entry, source);
        assert!(message.starts_with(expected), "{entry}: {message}");
    }
    RenamedProject::current_names_are_discovered("");
}

#[test]
fn the_new_name_follows_the_authored_spelling() {
    for (entry, source, expected) in [
        (
            RenamedProject::ORDERS_JAVA,
            "class OrdersController {\n  @PostConstruct\n  void start() {}\n}\n",
            "was renamed to OnStart; write OnStart.",
        ),
        (
            RenamedProject::ORDERS_PYTHON,
            "class OrdersController:\n    @post_construct\n    def start(self):\n        pass\n",
            "was renamed to on_start; write on_start.",
        ),
        (
            RenamedProject::ORDERS_RUST,
            "#[yon::cacheconfig]\npub struct OrdersController;\n",
            "was renamed to cache_settings; write cache_settings.",
        ),
        (
            RenamedProject::ORDERS_JAVASCRIPT,
            "class OrdersController {\n@postConstruct\nstart() {}\n}\n",
            "was renamed to onStart; write onStart.",
        ),
    ] {
        let message = RenamedProject::refusal(entry, source);
        assert!(message.contains(expected), "{entry}: {message}");
    }
}

#[test]
fn the_message_names_the_new_annotation_and_the_migration() {
    let message = RenamedProject::refusal(
        RenamedProject::ORDERS_JAVA,
        "@Scope(\"request\")\nclass OrdersController {}\n",
    );
    assert!(
        message.starts_with("'Scope' was renamed to Lifetime; write Lifetime."),
        "{message}"
    );
    assert!(message.contains(RenamedProject::MIGRATION), "{message}");
    RenamedProject::current_names_are_discovered("@Lifetime(\"request\")\n");
}

#[test]
fn lowering_refuses_an_old_name_in_javascript_and_in_every_other_language() {
    let javascript = RenamedProject::refusal(
        RenamedProject::ORDERS_JAVASCRIPT,
        "class OrdersController {\n@Autowired\nstore;\n}\n",
    );
    assert!(javascript.contains("renamed to Needs"), "{javascript}");
    let python = RenamedProject::refusal(
        RenamedProject::ORDERS_PYTHON,
        "@cache_config({})\nclass OrdersController:\n    pass\n",
    );
    assert!(python.contains("renamed to cache_settings"), "{python}");
    let csharp = RenamedProject::refusal(
        RenamedProject::ORDERS_CSHARP,
        "[Transactional({})]\npublic class OrdersController {}\n",
    );
    assert!(csharp.contains("renamed to AllOrNothing"), "{csharp}");
}

#[test]
fn needs_on_a_yon_class_is_left_to_the_yon_provider_graph() {
    let entry = "server/controllers/MoneyController.py";
    RenamedProject::discovered(
        entry,
        &[
            (
                entry,
                "@request_route(\"/money\")\n@public\n@needs(MoneyService)\nclass MoneyController:\n    def __init__(self, money_service):\n        self.money_service = money_service\n\n    @get_route\n    def get_money(self):\n        return {}\n",
            ),
            (
                "server/services/MoneyService.py",
                "@service\nclass MoneyService:\n    pass\n",
            ),
        ],
    );
}

#[test]
fn a_junit_style_test_marker_on_a_method_is_refused() {
    let javascript = RenamedProject::refusal(
        RenamedProject::ORDERS_JAVASCRIPT,
        "@RequestRoute(\"/orders\")\n@Public\nclass OrdersController {\n@Test\ntestTotal() {}\n@GetRoute\ngetOrders() { return {}; }\n}\n",
    );
    assert!(javascript.contains("is on a method"), "{javascript}");
    let csharp = RenamedProject::refusal(
        RenamedProject::ORDERS_CSHARP,
        "[RequestRoute(\"/orders\")]\n[Public]\npublic class OrdersController {\n    [SetUp]\n    public void Prepare() {}\n    [GetRoute]\n    public object GetOrders() { return null; }\n}\n",
    );
    assert!(csharp.contains("is on a method"), "{csharp}");
}

#[test]
fn an_old_route_or_client_name_explains_the_new_one() {
    let controller = RenamedProject::refusal(
        RenamedProject::ORDERS_JAVA,
        "@Controller\nclass OrdersController {}\n",
    );
    assert!(
        controller
            .starts_with("'@Controller' is written @RequestRoute in yckr: it marks a controller"),
        "{controller}"
    );
    let python = RenamedProject::refusal(
        RenamedProject::ORDERS_PYTHON,
        "class OrdersController:\n    @post_mapping\n    def create(self):\n        return {}\n",
    );
    assert!(python.contains("@post_route"), "{python}");
    assert!(python.contains("answers POST requests"), "{python}");
    let client = RenamedProject::refusal(
        RenamedProject::ORDERS_JAVA,
        "@HTTPExchange\ninterface CatalogClient {}\n",
    );
    assert!(client.contains("@HTTPClient"), "{client}");
    assert!(client.contains(RenamedProject::MIGRATION), "{client}");
}
