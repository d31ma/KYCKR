use super::ContentKind;
use std::fmt::Write as _;

pub struct SafetyHeaders;

impl SafetyHeaders {
    const PAGE_EXTENSIONS: [&'static str; 7] = ["html", "htm", "xhtml", "svg", "xml", "js", "mjs"];

    #[must_use]
    pub fn for_file(path: &str, inline: bool, kind: &ContentKind) -> Vec<(String, String)> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut headers = vec![
            Self::pair("content-type", kind.value),
            Self::pair("x-content-type-options", "nosniff"),
            Self::pair("cache-control", "no-store"),
            Self::pair("accept-ranges", "bytes"),
            Self::pair(
                "content-disposition",
                &Self::disposition(name, Self::is_inline(inline, kind)),
            ),
        ];
        headers.extend(Self::sandbox(name));
        headers
    }

    fn is_inline(inline: bool, kind: &ContentKind) -> bool {
        inline && kind.known
    }

    fn pair(name: &str, value: &str) -> (String, String) {
        (String::from(name), String::from(value))
    }

    fn disposition(name: &str, inline: bool) -> String {
        format!(
            "{}; filename=\"{}\"; filename*=UTF-8''{}",
            Self::kind(inline),
            Self::plain_name(name),
            Self::encoded_name(name)
        )
    }

    fn kind(inline: bool) -> &'static str {
        if inline {
            return "inline";
        }
        "attachment"
    }

    fn plain_name(name: &str) -> String {
        name.chars().map(Self::plain_character).collect()
    }

    fn plain_character(character: char) -> char {
        if character.is_ascii_graphic() && character != '"' && character != '\\' {
            return character;
        }
        '_'
    }

    fn encoded_name(name: &str) -> String {
        let mut text = String::new();
        for byte in name.bytes() {
            Self::encode_byte(&mut text, byte);
        }
        text
    }

    fn encode_byte(text: &mut String, byte: u8) {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            text.push(char::from(byte));
            return;
        }
        let _ = write!(text, "%{byte:02X}");
    }

    fn sandbox(name: &str) -> Option<(String, String)> {
        let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
        Self::PAGE_EXTENSIONS
            .contains(&extension.as_str())
            .then(|| Self::pair("content-security-policy", "sandbox"))
    }
}
