use crate::Failure;
use crate::KyckrCode;
use crate::route_types::ModelTable;
use serde_json::Value;
use std::path::Path;
use yckr_core::failure::diagnostic;

pub(crate) struct TopicStreams;

impl TopicStreams {
    const REALM: &'static str = "client";
    const UNREADABLE_MODELS: u16 = 1605;
    const TOPIC_PATH: &'static str = "/.tachyon/topics/";

    pub(crate) fn read(snapshot_root: &Path, extension: &str) -> Result<Value, Failure> {
        let readers = [Self::topic_names, Self::cpp_topic_names];
        let cpp = extension == "hpp";
        let names = readers[usize::from(cpp)](snapshot_root, extension)?;
        Ok(Self::paths(&names))
    }

    fn topic_names(snapshot_root: &Path, extension: &str) -> Result<Vec<String>, Failure> {
        let models = ModelTable::read_realm(snapshot_root, Self::REALM, extension)
            .map_err(|message| Self::unreadable(&message))?;
        Ok(models.topic_names())
    }

    fn cpp_topic_names(snapshot_root: &Path, _extension: &str) -> Result<Vec<String>, Failure> {
        crate::tac_cpp::CppModel::topics(snapshot_root)
    }

    fn unreadable(message: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::of(Self::UNREADABLE_MODELS),
            message,
            None,
            None,
        ))
    }

    fn paths(names: &[String]) -> Value {
        Value::Object(
            names
                .iter()
                .map(String::as_str)
                .filter_map(Self::entry)
                .collect(),
        )
    }

    fn entry(name: &str) -> Option<(String, Value)> {
        let slug = yckr_core::topics::Topics::slug(name)?;
        let path = format!("{}{slug}", Self::TOPIC_PATH);
        Some((name.to_owned(), Value::String(path)))
    }
}
