#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use yckr_core::renamed::RenamedAnnotation;

    #[test]
    fn every_spelling_of_an_old_name_finds_the_new_name() {
        for authored in ["Autowired", "autowired", "yon::autowired", "tac::Autowired"] {
            assert_eq!(RenamedAnnotation::new_name(authored), Some("Needs"));
        }
        assert_eq!(
            RenamedAnnotation::new_name("required_args_constructor"),
            Some("NeedsAll")
        );
        assert_eq!(RenamedAnnotation::new_name("Needs"), None);
    }

    #[test]
    fn the_new_name_follows_the_authored_spelling() {
        assert_eq!(
            RenamedAnnotation::spelled_like("PostConstruct", "OnStart"),
            "OnStart"
        );
        assert_eq!(
            RenamedAnnotation::spelled_like("post_construct", "OnStart"),
            "on_start"
        );
        assert_eq!(
            RenamedAnnotation::spelled_like("yon::cacheconfig", "CacheSettings"),
            "cache_settings"
        );
        assert_eq!(
            RenamedAnnotation::spelled_like("postConstruct", "OnStart"),
            "onStart"
        );
    }

    #[test]
    fn the_message_names_the_new_annotation_and_the_migration() {
        assert_eq!(RenamedAnnotation::message("Lifetime"), None);
        let message = RenamedAnnotation::message("Scope").unwrap_or_default();
        assert!(
            message.starts_with("'Scope' was renamed to Lifetime; write Lifetime."),
            "{message}"
        );
        assert!(
            message.contains("yckr --kw migrate fix --write"),
            "{message}"
        );
    }

    fn lowering_error(file: &str, source: &str) -> String {
        let failure =
            crate::behavior::lower(std::path::Path::new(file), source, "yon").expect_err(source);
        failure.diagnostics()[0].message.clone()
    }

    #[test]
    fn lowering_refuses_an_old_name_in_javascript_and_in_every_other_language() {
        let javascript = lowering_error("yon.js", "class Orders {\n@Autowired\nstore;\n}\n");
        assert!(javascript.contains("renamed to Needs"), "{javascript}");
        let python = lowering_error("yon.py", "@cache_config({})\nclass Orders:\n    pass\n");
        assert!(python.contains("renamed to cache_settings"), "{python}");
        let csharp = lowering_error("yon.cs", "[Transactional({})]\npublic class Orders {}\n");
        assert!(csharp.contains("renamed to AllOrNothing"), "{csharp}");
    }

    #[test]
    fn needs_on_a_yon_class_is_left_to_the_yon_provider_graph() {
        let source =
            "@needs(MoneyService)\nclass MoneyController:\n    def GET(self):\n        return {}\n";
        crate::behavior::lower(std::path::Path::new("yon.py"), source, "yon")
            .expect("class-level Needs lists providers");
    }

    #[test]
    fn a_junit_style_test_marker_on_a_method_is_refused() {
        let javascript = crate::behavior::lower(
            std::path::Path::new("yon.js"),
            "class Orders {\n@Test\ntestTotal() {}\n}\n",
            "yon",
        );
        assert!(javascript.is_err(), "{javascript:?}");
        let csharp = crate::behavior::lower(
            std::path::Path::new("yon.cs"),
            "public class Orders {\n    [SetUp]\n    public void Prepare() {}\n}\n",
            "yon",
        );
        assert!(csharp.is_err(), "{csharp:?}");
    }

    #[test]
    fn an_old_route_or_client_name_explains_the_new_one() {
        use yckr_core::renamed::RoutingRename;
        let controller = RoutingRename::message("Controller").unwrap_or_default();
        assert!(
            controller.starts_with(
                "'@Controller' is written @RequestRoute in Tachyon: it marks a controller"
            ),
            "{controller}"
        );
        let python = RoutingRename::message("post_mapping").unwrap_or_default();
        assert!(python.contains("@post_route"), "{python}");
        assert!(python.contains("answers POST requests"), "{python}");
        let client = RoutingRename::message("HTTPExchange").unwrap_or_default();
        assert!(client.contains("@HTTPClient"), "{client}");
        assert_eq!(RoutingRename::snake_case("HTTPClient"), "http_client");
        assert_eq!(RoutingRename::snake_case("GetRequest"), "get_request");
        assert_eq!(RoutingRename::message("RequestRoute"), None);
    }
}
