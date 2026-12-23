use crate::handler_declaration::lowercase_extension;
use std::path::Path;

pub(super) struct TestUnitParameterMarks;

impl TestUnitParameterMarks {
    const TEST_FOLDER: &'static str = "server/tests";
    const JAVA_FORM: &'static str = "@interface {name} { String value() default \"\"; }";
    const FORMS: [(&'static str, &'static str); 3] = [
        ("java", Self::JAVA_FORM),
        ("groovy", Self::JAVA_FORM),
        ("kt", "annotation class {name}(val value: String = \"\")"),
    ];
    const NAME: &'static str = "{name}";
    const DECLARED: [&'static str; 2] = ["@interface", "annotation class"];
    const NAMES: [&'static str; 8] = [
        "FromPath",
        "FromQuery",
        "FromHeader",
        "FromCookie",
        "FromBody",
        "FromBodyFile",
        "FromIdentity",
        "FromJobs",
    ];

    pub(super) fn declarations(relative_source: &Path, lowered: &str) -> String {
        Self::test_form(relative_source)
            .map(|form| Self::needed(form, lowered))
            .unwrap_or_default()
    }

    fn test_form(relative_source: &Path) -> Option<&'static str> {
        if !relative_source.starts_with(Self::TEST_FOLDER) {
            return None;
        }
        Self::form(&lowercase_extension(relative_source))
    }

    fn form(extension: &str) -> Option<&'static str> {
        Self::FORMS
            .into_iter()
            .find(|(language, _)| *language == extension)
            .map(|(_, form)| form)
    }

    fn needed(form: &str, lowered: &str) -> String {
        Self::NAMES
            .into_iter()
            .filter(|name| Self::needs_declaration(lowered, name))
            .map(|name| format!("\n{}\n", form.replace(Self::NAME, name)))
            .collect::<Vec<String>>()
            .concat()
    }

    fn needs_declaration(lowered: &str, name: &str) -> bool {
        let used = Self::contains_word(lowered, &format!("@{name}"));
        let declared = Self::DECLARED
            .into_iter()
            .any(|word| Self::contains_word(lowered, &format!("{word} {name}")));
        [used, declared] == [true, false]
    }

    fn contains_word(text: &str, word: &str) -> bool {
        text.split(word)
            .skip(1)
            .any(|rest| !rest.starts_with(|letter: char| letter.is_alphanumeric()))
    }
}

#[cfg(test)]
mod tests {
    use super::TestUnitParameterMarks;
    use std::path::Path;

    #[test]
    fn a_java_test_unit_declares_only_the_marks_its_controllers_use() {
        let declared = TestUnitParameterMarks::declarations(
            Path::new("server/tests/PetTest.java"),
            "void put(@FromBodyFile String path, @FromPath(\"id\") long id) {}",
        );
        assert_eq!(
            declared,
            "\n@interface FromPath { String value() default \"\"; }\n\n@interface FromBodyFile { String value() default \"\"; }\n"
        );
    }

    #[test]
    fn a_controller_and_another_language_get_no_declarations() {
        for path in ["server/controllers/Pets.java", "server/tests/PetTest.py"] {
            let declared =
                TestUnitParameterMarks::declarations(Path::new(path), "@FromPath long id");
            assert_eq!(declared, "", "{path}");
        }
    }

    #[test]
    fn a_mark_that_the_unit_declares_is_not_declared_again() {
        let declared = TestUnitParameterMarks::declarations(
            Path::new("server/tests/PetTest.java"),
            "@interface FromPath {} void read(@FromPath long id) {}",
        );
        assert_eq!(declared, "");
    }
}
