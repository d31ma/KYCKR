use super::FileBody;

pub struct FileReply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Option<FileBody>,
}

impl FileReply {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}
