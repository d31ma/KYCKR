use std::mem;

#[derive(Default)]
pub struct GuideText {
    pub prose: String,
    pub code: String,
    paragraph: String,
    is_fenced: bool,
}

impl GuideText {
    const FENCE: &'static str = "```";
    const CODE_MARK: char = '`';
    const LINK_START: &'static str = "](";
    const LINK_END: char = ')';

    pub fn split(markdown: &str) -> Self {
        let mut text = Self::default();
        for line in markdown.lines() {
            text.add_line(line);
        }
        text.finish_paragraph();
        text
    }

    fn add_line(&mut self, line: &str) {
        match (line.trim_start().starts_with(Self::FENCE), self.is_fenced) {
            (true, _) => self.switch_fence(),
            (false, true) => Self::add(&mut self.code, line),
            (false, false) => self.add_paragraph_line(line),
        }
    }

    fn switch_fence(&mut self) {
        self.finish_paragraph();
        self.is_fenced = !self.is_fenced;
    }

    fn add_paragraph_line(&mut self, line: &str) {
        if line.trim().is_empty() {
            self.finish_paragraph();
        }
        Self::add(&mut self.paragraph, line.trim());
    }

    fn finish_paragraph(&mut self) {
        let paragraph = mem::take(&mut self.paragraph);
        for (index, piece) in paragraph.split(Self::CODE_MARK).enumerate() {
            self.add_piece(piece, index % 2 == 1);
        }
    }

    fn add_piece(&mut self, piece: &str, is_code: bool) {
        if is_code {
            Self::add(&mut self.code, piece);
        } else {
            self.add_prose(piece);
        }
    }

    fn add_prose(&mut self, piece: &str) {
        for (index, part) in piece.split(Self::LINK_START).enumerate() {
            self.add_prose_part(part, index > 0);
        }
    }

    fn add_prose_part(&mut self, part: &str, starts_with_target: bool) {
        let (target, prose) = part
            .split_once(Self::LINK_END)
            .filter(|_| starts_with_target)
            .unwrap_or(("", part));
        Self::add(&mut self.code, target);
        Self::add(&mut self.prose, prose);
    }

    fn add(text: &mut String, part: &str) {
        text.push_str(part);
        text.push(' ');
    }
}
