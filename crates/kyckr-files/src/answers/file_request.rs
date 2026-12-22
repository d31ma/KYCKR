#[derive(Debug, Clone, Default)]
pub struct FileRequest {
    pub head: bool,
    pub range: Option<String>,
    pub if_none_match: Option<String>,
    pub if_modified_since: Option<String>,
    pub if_range: Option<String>,
    pub handler_type: Option<String>,
}

impl FileRequest {
    #[must_use]
    pub fn from_headers(head: bool, headers: &[(String, String)]) -> Self {
        Self {
            head,
            range: Self::header(headers, "range"),
            if_none_match: Self::header(headers, "if-none-match"),
            if_modified_since: Self::header(headers, "if-modified-since"),
            if_range: Self::header(headers, "if-range"),
            handler_type: None,
        }
    }

    fn header(headers: &[(String, String)], name: &str) -> Option<String> {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim().to_owned())
    }
}
