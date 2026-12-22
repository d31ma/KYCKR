pub struct ContentKind {
    pub value: &'static str,
    pub known: bool,
}

impl ContentKind {
    const UNKNOWN: &'static str = "application/octet-stream";
    const TEXT: &'static str = "text/plain; charset=utf-8";
    const PASSIVE: [(&'static str, &'static str); 30] = [
        ("pdf", "application/pdf"),
        ("png", "image/png"),
        ("jpg", "image/jpeg"),
        ("jpeg", "image/jpeg"),
        ("gif", "image/gif"),
        ("webp", "image/webp"),
        ("avif", "image/avif"),
        ("bmp", "image/bmp"),
        ("heic", "image/heic"),
        ("txt", Self::TEXT),
        ("text", Self::TEXT),
        ("log", Self::TEXT),
        ("md", Self::TEXT),
        ("json", Self::TEXT),
        ("csv", "text/csv; charset=utf-8"),
        ("mp4", "video/mp4"),
        ("m4v", "video/mp4"),
        ("mov", "video/quicktime"),
        ("webm", "video/webm"),
        ("ogv", "video/ogg"),
        ("mp3", "audio/mpeg"),
        ("m4a", "audio/mp4"),
        ("aac", "audio/aac"),
        ("wav", "audio/wav"),
        ("flac", "audio/flac"),
        ("ogg", "audio/ogg"),
        ("oga", "audio/ogg"),
        ("opus", "audio/ogg"),
        ("mkv", "video/x-matroska"),
        ("tif", "image/tiff"),
    ];
    const ACTIVE: [(&'static str, &'static str); 9] = [
        ("html", "text/html; charset=utf-8"),
        ("htm", "text/html; charset=utf-8"),
        ("xhtml", "application/xhtml+xml"),
        ("svg", "image/svg+xml"),
        ("xml", "application/xml"),
        ("js", "text/javascript"),
        ("mjs", "text/javascript"),
        ("css", "text/css"),
        ("wasm", "application/wasm"),
    ];

    #[must_use]
    pub fn choose(name: &str, handler_type: Option<&str>, active_types: bool) -> Self {
        let table = Self::table(active_types);
        let picked = Self::pick(name, handler_type, &table);
        Self::from_pick(picked)
    }

    fn table(active_types: bool) -> Vec<(&'static str, &'static str)> {
        let mut table = Self::PASSIVE.to_vec();
        if active_types {
            table.extend(Self::ACTIVE);
        }
        table
    }

    fn pick(
        name: &str,
        handler_type: Option<&str>,
        table: &[(&'static str, &'static str)],
    ) -> Option<&'static str> {
        let chosen = handler_type.and_then(|text| Self::by_type(text, table));
        chosen.or_else(|| Self::by_name(name, table))
    }

    fn by_type(text: &str, table: &[(&'static str, &'static str)]) -> Option<&'static str> {
        let wanted = Self::essence(text);
        table
            .iter()
            .map(|(_, value)| *value)
            .find(|value| Self::essence(value) == wanted)
    }

    fn by_name(name: &str, table: &[(&'static str, &'static str)]) -> Option<&'static str> {
        let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
        table
            .iter()
            .find(|(ending, _)| *ending == extension)
            .map(|(_, value)| *value)
    }

    fn essence(text: &str) -> String {
        let main = text.split(';').next().unwrap_or(text);
        main.trim().to_ascii_lowercase()
    }

    fn from_pick(picked: Option<&'static str>) -> Self {
        match picked {
            Some(value) => Self { value, known: true },
            None => Self {
                value: Self::UNKNOWN,
                known: false,
            },
        }
    }
}
