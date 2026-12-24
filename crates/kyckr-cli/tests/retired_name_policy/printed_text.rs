pub struct PrintedText<'source> {
    rest: &'source str,
    quotes: &'static [char],
}

impl<'source> PrintedText<'source> {
    const ESCAPE: char = '\\';
    const COMMENT: &'static str = "//";
    const RAW_MARK: char = '#';
    const RAW_STARTS: [&'static str; 2] = ["r#", "r\""];
    const QUOTED_QUOTES: [&'static str; 2] = ["'\"'", "'\\\"'"];
    const DOUBLE_QUOTE: &'static [char] = &['"'];
    const BOTH_QUOTES: &'static [char] = &['"', '\''];
    const ONE_QUOTE_LANGUAGES: [&'static str; 5] = ["rs", "cs", "go", "java", "kt"];

    pub fn messages(source: &'source str, extension: &str) -> Vec<&'source str> {
        let text = Self {
            rest: source,
            quotes: Self::quotes(extension),
        };
        text.filter(|literal| literal.contains(' ')).collect()
    }

    fn quotes(extension: &str) -> &'static [char] {
        if Self::ONE_QUOTE_LANGUAGES.contains(&extension) {
            Self::DOUBLE_QUOTE
        } else {
            Self::BOTH_QUOTES
        }
    }

    fn literal_at_start(&self) -> Option<(&'source str, &'source str)> {
        if self.is_raw_start() {
            return self.raw_literal();
        }
        let quote = self.rest.chars().next()?;
        self.quotes
            .contains(&quote)
            .then(|| Self::quoted_literal(&self.rest[1..], quote))
    }

    fn is_raw_start(&self) -> bool {
        Self::RAW_STARTS
            .iter()
            .any(|start| self.rest.starts_with(start))
    }

    fn raw_literal(&self) -> Option<(&'source str, &'source str)> {
        let marked = &self.rest[1..];
        let body = marked.trim_start_matches(Self::RAW_MARK);
        let marks = &marked[..marked.len() - body.len()];
        body.strip_prefix('"')?.split_once(&format!("\"{marks}"))
    }

    fn quoted_literal(body: &'source str, quote: char) -> (&'source str, &'source str) {
        let mut is_escaped = false;
        let end = body.find(|character: char| {
            let is_end = character == quote && !is_escaped;
            is_escaped = character == Self::ESCAPE && !is_escaped;
            is_end
        });
        end.map_or((body, ""), |end| (&body[..end], &body[end + 1..]))
    }

    fn after_other_text(&self) -> &'source str {
        if self.rest.starts_with(Self::COMMENT) {
            return self.rest.split_once('\n').map_or("", |(_, rest)| rest);
        }
        Self::QUOTED_QUOTES
            .iter()
            .find_map(|quoted| self.rest.strip_prefix(quoted))
            .unwrap_or_else(|| Self::after_one_character(self.rest))
    }

    fn after_one_character(text: &str) -> &str {
        let mut characters = text.chars();
        characters.next();
        characters.as_str()
    }

    fn is_quoted_quote(&self) -> bool {
        Self::QUOTED_QUOTES
            .iter()
            .any(|quoted| self.rest.starts_with(quoted))
    }
}

impl<'source> Iterator for PrintedText<'source> {
    type Item = &'source str;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.rest.is_empty() {
            let literal = self.literal_at_start().filter(|_| !self.is_quoted_quote());
            self.rest = literal.map_or_else(|| self.after_other_text(), |(_, rest)| rest);
            if let Some((text, _)) = literal {
                return Some(text);
            }
        }
        None
    }
}
