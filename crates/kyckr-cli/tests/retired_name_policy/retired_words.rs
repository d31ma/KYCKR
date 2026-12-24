pub struct RetiredWords;

impl RetiredWords {
    const PARTS: [[&'static str; 2]; 6] = [
        ["t", "y"],
        ["fy", "lo"],
        ["tach", "yon"],
        ["dy", "ckr"],
        ["t", "ac"],
        ["y", "on"],
    ];
    const IDENTIFIER_MARKS: [char; 4] = ['_', '.', '/', '-'];

    pub fn identifiers(text: &str) -> Vec<String> {
        text.split(Self::ends_an_identifier)
            .map(|identifier| identifier.trim_matches('.'))
            .filter(|identifier| Self::holds_a_retired_word(identifier))
            .map(str::to_string)
            .collect()
    }

    fn ends_an_identifier(character: char) -> bool {
        !character.is_ascii_alphanumeric() && !Self::IDENTIFIER_MARKS.contains(&character)
    }

    fn holds_a_retired_word(identifier: &str) -> bool {
        identifier
            .split(|character: char| !character.is_ascii_alphabetic())
            .flat_map(Self::words)
            .any(|word| Self::is_retired(&word))
    }

    fn words(letters: &str) -> Vec<String> {
        let mut words = vec![String::new()];
        let mut previous = 'A';
        for letter in letters.chars() {
            if previous.is_ascii_lowercase() && letter.is_ascii_uppercase() {
                words.push(String::new());
            }
            words
                .last_mut()
                .into_iter()
                .for_each(|word| word.push(letter));
            previous = letter;
        }
        words
    }

    fn is_retired(word: &str) -> bool {
        Self::PARTS
            .iter()
            .any(|parts| word.eq_ignore_ascii_case(&parts.concat()))
    }
}
