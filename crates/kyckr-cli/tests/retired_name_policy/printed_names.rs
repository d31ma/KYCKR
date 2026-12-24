use super::printed_text::PrintedText;
use super::retired_words::RetiredWords;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub struct PrintedNames {
    listed: Vec<&'static str>,
}

impl PrintedNames {
    pub const SOURCE_FOLDER: &'static str = "src";
    const LINE_MARKS: [&'static str; 3] = ["\\n", "\\r", "\\t"];
    const LANGUAGES: [&'static str; 11] = [
        "rs", "mjs", "py", "rb", "cs", "dart", "go", "java", "kt", "lua", "php",
    ];

    pub fn listed() -> Self {
        Self {
            listed: include_str!("listed_printed_names.txt").lines().collect(),
        }
    }

    pub fn is_program_source(path: &Path) -> bool {
        let is_known = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| Self::LANGUAGES.contains(&extension));
        is_known
            && path
                .components()
                .any(|part| part.as_os_str() == Self::SOURCE_FOLDER)
    }

    pub fn messages_of(path: &Path) -> Result<Vec<String>, std::io::Error> {
        let source = fs::read_to_string(path)?;
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        Ok(PrintedText::messages(&source, extension)
            .into_iter()
            .map(str::to_string)
            .collect())
    }

    pub fn unlisted(&self, message: &str) -> Vec<String> {
        let mut identifiers = RetiredWords::identifiers(&self.without_listed_phrases(message));
        identifiers.retain(|identifier| !self.listed.contains(&identifier.as_str()));
        identifiers
    }

    fn without_listed_phrases(&self, message: &str) -> String {
        let text = Self::LINE_MARKS
            .iter()
            .fold(message.to_string(), |text, mark| text.replace(mark, " "));
        self.listed
            .iter()
            .filter(|name| Self::is_phrase(name))
            .fold(text, |text, name| text.replace(name, " "))
    }

    fn is_phrase(name: &str) -> bool {
        RetiredWords::identifiers(name) != [name]
    }

    pub fn unused(&self, messages: &[String]) -> BTreeSet<&'static str> {
        self.listed
            .iter()
            .copied()
            .filter(|name| !messages.iter().any(|message| message.contains(name)))
            .collect()
    }
}
