pub struct JobText;

impl JobText {
    const TITLE_CHARACTERS: usize = 200;
    const ERROR_CHARACTERS: usize = 500;

    #[must_use]
    pub fn title(text: &str) -> Option<String> {
        Self::shortened(text, Self::TITLE_CHARACTERS)
    }

    #[must_use]
    pub fn error(text: &str) -> Option<String> {
        Self::shortened(text, Self::ERROR_CHARACTERS)
    }

    fn shortened(text: &str, most: usize) -> Option<String> {
        let plain = text.replace(char::is_control, " ");
        let short: String = plain.trim().chars().take(most).collect();
        Some(short).filter(|short| !short.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::JobText;

    #[test]
    fn a_title_is_cut_after_200_characters_and_not_inside_one() {
        let title = JobText::title(&"é".repeat(300));
        assert_eq!(title, Some("é".repeat(200)));
    }

    #[test]
    fn control_characters_become_spaces() {
        assert_eq!(JobText::error("a\u{1b}b\n"), Some(String::from("a b")));
    }

    #[test]
    fn a_blank_text_is_no_text() {
        assert_eq!(JobText::title(" \n"), None);
    }
}
