use super::guide_text::GuideText;
use super::retired_words::RetiredWords;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub struct GuideNames {
    messages: BTreeSet<String>,
    identifiers: BTreeSet<String>,
}

impl GuideNames {
    const GUIDES: &'static str = "docs";
    const DECISION_RECORDS: &'static str = "adr";
    const MILESTONE_RECORDS: [&'static str; 12] = [
        "PHASE_0_EVIDENCE.md",
        "PHASE_1_EVIDENCE.md",
        "PHASE_1_SPEC.md",
        "PHASE_2_EVIDENCE.md",
        "PHASE_2_SPEC.md",
        "PHASE_3_EVIDENCE.md",
        "PHASE_3_SPEC.md",
        "PHASE_4_EVIDENCE.md",
        "PHASE_4_SPEC.md",
        "PHASE_5_EVIDENCE.md",
        "PHASE_5_SPEC.md",
        "PHASE_6_SPEC.md",
    ];

    pub fn listed() -> Self {
        let (messages, identifiers) = include_str!("listed_identifiers.txt")
            .lines()
            .map(str::to_string)
            .partition(|line| line.contains(' '));
        Self {
            messages,
            identifiers,
        }
    }

    pub fn guides(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut guides = Vec::new();
        let mut folders = vec![root.join(Self::GUIDES)];
        while let Some(folder) = folders.pop() {
            let (inner, files) = Self::entries(&folder)?;
            folders.extend(inner);
            guides.extend(files);
        }
        guides.sort();
        Ok(guides)
    }

    fn entries(folder: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), std::io::Error> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder)? {
            entries.push(entry?.path());
        }
        entries.retain(|path| !Self::is_record(path));
        Ok(entries.into_iter().partition(|path| path.is_dir()))
    }

    fn is_record(path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        name == Self::DECISION_RECORDS || Self::MILESTONE_RECORDS.contains(&name)
    }

    pub fn in_prose(markdown: &str) -> Vec<String> {
        RetiredWords::identifiers(&GuideText::split(markdown).prose)
    }

    pub fn unlisted_in_code(&self, markdown: &str) -> Vec<String> {
        let mut identifiers =
            RetiredWords::identifiers(&self.without_messages(&GuideText::split(markdown).code));
        identifiers.retain(|identifier| !self.identifiers.contains(identifier));
        identifiers
    }

    fn without_messages(&self, code: &str) -> String {
        self.messages
            .iter()
            .fold(code.to_string(), |text, message| text.replace(message, " "))
    }

    pub fn unused(&self, markdown: &str) -> Vec<String> {
        let code = GuideText::split(markdown).code;
        let used: BTreeSet<String> = RetiredWords::identifiers(&self.without_messages(&code))
            .into_iter()
            .collect();
        self.messages
            .iter()
            .filter(|message| !code.contains(message.as_str()))
            .chain(self.identifiers.difference(&used))
            .cloned()
            .collect()
    }
}
