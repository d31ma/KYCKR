use serde_json::{Map, Value};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobProgress {
    pub done: u64,
    pub total: u64,
    pub unit: String,
    pub text: Option<String>,
}

impl JobProgress {
    const MOST_BYTES: u64 = 4096;
    const MOST_UNIT_CHARACTERS: usize = 32;
    const MOST_TEXT_CHARACTERS: usize = 200;
    const DONE: &'static str = "done";
    const TOTAL: &'static str = "total";
    const UNIT: &'static str = "unit";
    const TEXT: &'static str = "text";

    #[must_use]
    pub fn read(path: &Path) -> Option<Self> {
        let text = Self::read_text(path)?;
        let value = serde_json::from_str::<Value>(&text).ok()?;
        Self::from_value(&value)
    }

    #[must_use]
    pub fn from_value(value: &Value) -> Option<Self> {
        let done = value.get(Self::DONE)?.as_u64()?;
        let total = value.get(Self::TOTAL)?.as_u64()?;
        let unit = Self::short(value.get(Self::UNIT)?, Self::MOST_UNIT_CHARACTERS)?;
        Self::text_fits(value.get(Self::TEXT)).then_some(())?;
        let text = value
            .get(Self::TEXT)
            .and_then(Value::as_str)
            .map(str::to_owned);
        Some(Self {
            done,
            total,
            unit,
            text,
        })
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut fields = Map::new();
        fields.insert(Self::DONE.to_owned(), Value::from(self.done));
        fields.insert(Self::TOTAL.to_owned(), Value::from(self.total));
        fields.insert(Self::UNIT.to_owned(), Value::from(self.unit.clone()));
        Self::add_text(&mut fields, self.text.as_deref());
        Value::Object(fields)
    }

    fn read_text(path: &Path) -> Option<String> {
        let mut text = String::new();
        File::open(path)
            .ok()?
            .take(Self::MOST_BYTES)
            .read_to_string(&mut text)
            .ok()?;
        Some(text)
    }

    fn short(value: &Value, most: usize) -> Option<String> {
        let text = value.as_str()?;
        (text.chars().count() <= most).then(|| text.to_owned())
    }

    fn text_fits(value: Option<&Value>) -> bool {
        match value {
            None | Some(Value::Null) => true,
            Some(found) => Self::short(found, Self::MOST_TEXT_CHARACTERS).is_some(),
        }
    }

    fn add_text(fields: &mut Map<String, Value>, text: Option<&str>) {
        if let Some(text) = text {
            fields.insert(Self::TEXT.to_owned(), Value::from(text));
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobProgress;
    use serde_json::json;

    #[test]
    fn a_full_value_reads_back() {
        let value = json!({"done": 3, "total": 9, "unit": "bytes", "text": "copying"});
        let progress = JobProgress::from_value(&value).expect("progress");
        assert_eq!(progress.to_value(), value);
    }

    #[test]
    fn the_text_is_optional() {
        let value = json!({"done": 0, "total": 0, "unit": "files"});
        let progress = JobProgress::from_value(&value).expect("progress");
        assert_eq!(progress.text, None);
        assert_eq!(progress.to_value(), value);
    }

    #[test]
    fn a_negative_count_is_no_progress() {
        let value = json!({"done": -1, "total": 9, "unit": "bytes"});
        assert_eq!(JobProgress::from_value(&value), None);
    }

    #[test]
    fn a_long_unit_is_no_progress() {
        let value = json!({"done": 1, "total": 9, "unit": "u".repeat(33)});
        assert_eq!(JobProgress::from_value(&value), None);
    }

    #[test]
    fn a_long_text_is_no_progress() {
        let value = json!({"done": 1, "total": 9, "unit": "bytes", "text": "t".repeat(201)});
        assert_eq!(JobProgress::from_value(&value), None);
    }

    #[test]
    fn a_missing_or_broken_file_is_no_progress() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("a1.json");
        assert_eq!(JobProgress::read(&path), None);
        std::fs::write(&path, "{\"done\":1,\"tot").expect("write");
        assert_eq!(JobProgress::read(&path), None);
    }
}
