use super::java_code::JavaCode;
use super::java_constructor_provider::JavaConstructorProvider;
use super::java_declaration::JavaDeclaration;
use super::java_need_owner::JavaNeedOwner;
use crate::Failure;
use crate::KyckrCode;
use std::path::Path;
use yckr_core::failure::{diagnostic, source_span};

pub(super) struct JavaPreferenceConstructor<'a> {
    path: &'a Path,
    class: &'a str,
    code: JavaCode,
    needs: &'a JavaNeedOwner<'a>,
}

impl<'a> JavaPreferenceConstructor<'a> {
    pub(super) fn read(
        path: &'a Path,
        source: &str,
        class: &'a str,
        needs: &'a JavaNeedOwner<'a>,
    ) -> Result<Vec<JavaConstructorProvider>, Failure> {
        let reader = Self {
            path,
            class,
            code: JavaCode::new(source),
            needs,
        };
        let found = reader.constructors();
        let defaults = Self::defaults(&found);
        let preferences = reader.preferences(&found);
        let parameters = reader.parameters(&found, defaults, &preferences)?;
        reader.checked(&parameters)
    }

    fn parameters(
        &self,
        found: &[Vec<(String, String)>],
        defaults: usize,
        preferences: &[Vec<(String, String)>],
    ) -> Result<Vec<(String, String)>, Failure> {
        match (found, defaults, preferences) {
            ([], _, _) | (_, 1.., _) => Ok(Vec::new()),
            (_, 0, [parameters]) | ([parameters], 0, []) => Ok(parameters.clone()),
            (_, 0, []) => Err(self.failure("No Java browser constructor can be called without arguments or with only supported browser providers.")),
            _ => Err(self.failure("More than one Java browser provider constructor is available; browser injection needs an unambiguous constructor.")),
        }
    }

    fn defaults(found: &[Vec<(String, String)>]) -> usize {
        found
            .iter()
            .filter(|parameters| parameters.is_empty())
            .count()
    }

    fn preferences(&self, found: &[Vec<(String, String)>]) -> Vec<Vec<(String, String)>> {
        found
            .iter()
            .filter(|parameters| self.preference_only(parameters))
            .cloned()
            .collect()
    }

    fn preference_only(&self, parameters: &[(String, String)]) -> bool {
        parameters
            .iter()
            .all(|(kind, name)| self.provider(kind, name).is_ok_and(|found| found.is_some()))
    }

    fn provider(&self, kind: &str, name: &str) -> Result<Option<JavaConstructorProvider>, Failure> {
        JavaConstructorProvider::read(kind, name).map_or_else(
            || self.needs.provider(kind, name),
            |provider| Ok(Some(provider)),
        )
    }

    fn constructors(&self) -> Vec<Vec<(String, String)>> {
        self.code
            .declaration("class", self.class)
            .and_then(|declared| self.code.body_after(declared))
            .map(|body| self.code.member_headers(&body))
            .unwrap_or_default()
            .iter()
            .filter_map(|header| {
                JavaDeclaration::parse(&self.code.text(header)).constructor_parameters(self.class)
            })
            .collect()
    }

    fn checked(
        &self,
        parameters: &[(String, String)],
    ) -> Result<Vec<JavaConstructorProvider>, Failure> {
        parameters
            .iter()
            .map(|(kind, name)| self.supported(kind, name))
            .collect()
    }

    fn supported(&self, kind: &str, name: &str) -> Result<JavaConstructorProvider, Failure> {
        self.provider(kind, name)?.ok_or_else(|| self.failure(&format!("Java browser constructor injection supports PreferenceStrings, ApplicationEventPublisher and the Java services of the page; {kind} needs its own provider adapter.")))
    }

    fn failure(&self, message: &str) -> Failure {
        let at = self
            .code
            .declaration("class", self.class)
            .unwrap_or_default();
        Failure::one(diagnostic(
            KyckrCode::of(1405),
            message,
            None,
            source_span(&self.path.to_string_lossy(), at, at + 1),
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::{JavaNeedOwner, JavaPreferenceConstructor};
    use std::path::Path;

    #[test]
    fn preference_constructors_preserve_order_and_ignore_other_class_constructors() {
        let source = "class Other { Other(String ignored) {} }\nclass ChoiceService {\n private final PreferenceStrings preferences;\n ChoiceService(final PreferenceStrings preferences) { this.preferences = preferences; }\n String answer() { return preferences.read(\"tachyon.platform\"); }\n}";
        let names = JavaPreferenceConstructor::read(
            Path::new("client/services/ChoiceService.java"),
            source,
            "ChoiceService",
            &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
        )
        .expect("typed browser constructor");
        assert_eq!(
            names
                .iter()
                .map(super::JavaConstructorProvider::name)
                .collect::<Vec<_>>(),
            ["preferences"]
        );
    }

    #[test]
    fn an_existing_no_argument_constructor_keeps_its_factory_path_with_overloads() {
        for source in [
            "class ChoiceService { ChoiceService() {} ChoiceService(String unrelated) {} }",
            "class ChoiceService { ChoiceService(PreferenceStrings port) {} ChoiceService() {} }",
            "class ChoiceService { String answer() { return \"implicit\"; } }",
        ] {
            let names = JavaPreferenceConstructor::read(
                Path::new("client/services/ChoiceService.java"),
                source,
                "ChoiceService",
                &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
            )
            .expect("existing no-argument factory");
            assert!(names.is_empty(), "{source}");
        }
    }

    #[test]
    fn one_preference_constructor_is_selected_among_unrelated_argument_overloads() {
        let source = "class ChoiceService { ChoiceService(String unrelated) {} ChoiceService(PreferenceStrings port) {} }";
        let names = JavaPreferenceConstructor::read(
            Path::new("client/services/ChoiceService.java"),
            source,
            "ChoiceService",
            &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
        )
        .expect("unambiguous preference constructor");
        assert_eq!(
            names
                .iter()
                .map(super::JavaConstructorProvider::name)
                .collect::<Vec<_>>(),
            ["port"]
        );
    }

    #[test]
    fn unsupported_and_ambiguous_argument_only_browser_constructors_are_located_errors() {
        for (source, message) in [
            (
                "class ChoiceService { ChoiceService(String unrelated) {} }",
                "String needs its own provider adapter",
            ),
            (
                "class ChoiceService { ChoiceService(String unrelated) {} ChoiceService(int other) {} }",
                "No Java browser constructor",
            ),
            (
                "class ChoiceService { ChoiceService(PreferenceStrings port) {} ChoiceService(PreferenceStrings first, PreferenceStrings second) {} }",
                "unambiguous constructor",
            ),
        ] {
            let failure = JavaPreferenceConstructor::read(
                Path::new("client/services/ChoiceService.java"),
                source,
                "ChoiceService",
                &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
            )
            .expect_err("unsupported constructor");
            let rendered = failure.to_string();
            assert!(rendered.contains("KY1405"), "{rendered}");
            assert!(rendered.contains("ChoiceService.java"), "{rendered}");
            assert!(rendered.contains(message), "{rendered}");
        }
    }
}

#[cfg(test)]
mod publisher_tests {
    #![allow(clippy::expect_used)]
    use super::{JavaConstructorProvider, JavaNeedOwner, JavaPreferenceConstructor};
    use std::path::Path;

    #[test]
    fn mixed_browser_constructor_providers_preserve_declared_order() {
        let source = "class ChoiceService { ChoiceService(ApplicationEventPublisher events, PreferenceStrings preferences) {} }";
        let providers = JavaPreferenceConstructor::read(
            Path::new("client/services/ChoiceService.java"),
            source,
            "ChoiceService",
            &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
        )
        .expect("supported constructor");
        assert_eq!(
            providers,
            [
                JavaConstructorProvider::Publisher(String::from("events")),
                JavaConstructorProvider::Preference(String::from("preferences"))
            ]
        );
    }

    #[test]
    fn legacy_no_argument_factory_remains_preferred_over_a_publisher_overload() {
        let source = "class ChoiceService { ChoiceService() {} ChoiceService(ApplicationEventPublisher events) {} }";
        let providers = JavaPreferenceConstructor::read(
            Path::new("client/services/ChoiceService.java"),
            source,
            "ChoiceService",
            &JavaNeedOwner::alone(Path::new("client/services/ChoiceService.java"), source),
        )
        .expect("legacy constructor");
        assert!(providers.is_empty());
    }
}
