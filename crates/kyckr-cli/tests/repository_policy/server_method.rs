pub struct ServerMethod {
    pub type_name: String,
    name: String,
    text: String,
    public: bool,
}

impl ServerMethod {
    const INDENT: &'static str = "    ";
    const TEST_MODULE: &'static str = "#[cfg(test)]\nmod ";
    const MODIFIERS: [&'static str; 4] = ["async", "const", "unsafe", "pub"];
    const OWN_RECEIVER: &'static str = "self";
    const NARROW_PUBLIC: &'static str = "pub(";

    pub fn all_in(source: &str) -> Vec<Self> {
        let production = source.split(Self::TEST_MODULE).next().unwrap_or(source);
        let mut type_name = String::new();
        let mut methods: Vec<Self> = Vec::new();
        for line in production.lines() {
            if line.starts_with("impl") {
                type_name = Self::implemented_type(line);
            }
            if let Some(method) = Self::starting_at(line, &type_name) {
                methods.push(method);
            } else if let Some(method) = methods.last_mut() {
                method.add_line(line);
            }
        }
        methods
    }

    fn implemented_type(line: &str) -> String {
        let written = line.rsplit(' ').find(|word| *word != "{").unwrap_or(line);
        written.split('<').next().unwrap_or(written).to_owned()
    }

    fn starting_at(line: &str, type_name: &str) -> Option<Self> {
        let declaration = line.strip_prefix(Self::INDENT).unwrap_or(line);
        let (modifiers, rest) = declaration.split_once("fn ")?;
        let only_modifiers = modifiers
            .split_whitespace()
            .all(|word| Self::MODIFIERS.contains(&word) || Self::is_narrow_public(word));
        if declaration.starts_with(' ') || !only_modifiers {
            return None;
        }
        Some(Self {
            type_name: type_name.to_owned(),
            name: rest.split(['(', '<']).next().unwrap_or(rest).to_owned(),
            text: declaration.trim().to_owned(),
            public: modifiers.starts_with("pub"),
        })
    }

    fn is_narrow_public(word: &str) -> bool {
        word.starts_with(Self::NARROW_PUBLIC) || word.ends_with(')')
    }

    fn add_line(&mut self, line: &str) {
        let added = line.trim();
        if !added.starts_with('.') {
            self.text.push(' ');
        }
        self.text.push_str(added);
    }

    pub fn full_name(&self) -> String {
        format!("{}::{}", self.type_name, self.name)
    }

    pub fn position_of(&self, wanted: &str) -> Option<usize> {
        self.positions_of(wanted).next()
    }

    pub fn position_outside_own_calls(&self, wanted: &str) -> Option<usize> {
        self.positions_of(wanted)
            .find(|start| !self.text[..*start].ends_with(Self::OWN_RECEIVER))
    }

    fn positions_of(&self, wanted: &str) -> impl Iterator<Item = usize> {
        self.text
            .match_indices(wanted)
            .filter(|(start, found)| self.ends_a_name(start + found.len()))
            .map(|(start, _)| start)
    }

    fn ends_a_name(&self, end: usize) -> bool {
        let last = self.text[..end].chars().next_back();
        let next = self.text[end..].chars().next();
        ![last, next]
            .iter()
            .all(|letter| letter.is_some_and(|letter| letter == '_' || letter.is_alphanumeric()))
    }

    pub fn call_of(&self, called: &Self) -> Option<usize> {
        let by_type = self.position_of(&called.full_name());
        let by_value = self.call_by_value(called);
        [by_type, by_value].into_iter().flatten().min()
    }

    fn call_by_value(&self, called: &Self) -> Option<usize> {
        let on_a_value = format!(".{}", called.name);
        if self.type_name == called.type_name {
            let on_own_type = self.position_of(&format!("Self::{}", called.name));
            return [on_own_type, self.position_of(&on_a_value)]
                .into_iter()
                .flatten()
                .min();
        }
        [called.public, called.takes_self()]
            .iter()
            .all(|reachable| *reachable)
            .then(|| self.position_outside_own_calls(&on_a_value))
            .flatten()
    }

    fn takes_self(&self) -> bool {
        self.text
            .split('{')
            .next()
            .is_some_and(|signature| signature.contains("self"))
    }
}
