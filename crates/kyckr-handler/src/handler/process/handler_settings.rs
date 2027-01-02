use crate::handler::{HandlerSource, LocalSockets};
use std::borrow::Cow;
use std::path::Path;
use tokio::process::Command;
use yckr_core::cpp_source::CppSource;
use yckr_source::application::ApplicationConfig;

pub(super) struct HandlerSettings<'application> {
    rooted: Option<Cow<'application, str>>,
}

impl<'application> HandlerSettings<'application> {
    const NAME: &'static str = "APPLICATION_JSON";
    const ROOTED_NAME: &'static str = "KYCKR_APPLICATION_JSON";
    const ROOT_KEY_END: char = ':';
    const ROOT_END: char = '}';

    pub(super) fn of(application: &'application ApplicationConfig) -> Self {
        Self {
            rooted: application.handler_json().map(LocalSockets::without_paths),
        }
    }

    pub(super) fn apply(&self, command: &mut Command) {
        Self::set(command, Self::ROOTED_NAME, self.rooted.as_deref());
        Self::set(command, Self::NAME, self.without_root());
    }

    pub(super) fn withhold_where_a_relay_would_pass_it(
        command: &mut Command,
        source: &HandlerSource,
    ) {
        Self::remove(command, Self::withheld_from(source));
    }

    fn remove(command: &mut Command, names: &[&str]) {
        for name in names {
            command.env_remove(name);
        }
    }

    fn withheld_from(source: &HandlerSource) -> &'static [&'static str] {
        if CppSource::is_cpp(Path::new(source.relative_path())) {
            return &[Self::NAME];
        }
        &[]
    }

    fn set(command: &mut Command, name: &str, value: Option<&str>) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }

    fn without_root(&self) -> Option<&str> {
        self.rooted
            .as_deref()
            .and_then(|rooted| rooted.split_once(Self::ROOT_KEY_END))
            .and_then(|(_, members)| members.strip_suffix(Self::ROOT_END))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::HandlerSettings;
    use serde_json::Value;
    use yckr_source::application::ApplicationConfig;

    struct SettingsFile;

    impl SettingsFile {
        const NESTED: &'static str =
            r#"{"catalog":{"size":20,"rate":0.1,"label":"a: {b}"},"tags":["x",{"y":null}]}"#;

        fn loaded(text: &str) -> ApplicationConfig {
            let root = tempfile::tempdir().expect("project");
            let folder = root.path().join("server");
            std::fs::create_dir(&folder).expect("folder");
            std::fs::write(folder.join("application.json"), text).expect("settings");
            ApplicationConfig::load(root.path()).expect("application")
        }
    }

    #[test]
    fn the_neutral_value_holds_the_members_of_the_file() {
        let application = SettingsFile::loaded(SettingsFile::NESTED);
        let settings = HandlerSettings::of(&application);
        let neutral = settings.without_root().expect("neutral value");
        let read: Value = serde_json::from_str(neutral).expect("JSON");
        let written: Value = serde_json::from_str(SettingsFile::NESTED).expect("JSON");
        assert_eq!(read, written);
    }

    #[test]
    fn the_rooted_value_holds_the_neutral_value_under_one_key() {
        let application = SettingsFile::loaded(SettingsFile::NESTED);
        let settings = HandlerSettings::of(&application);
        let rooted: Value =
            serde_json::from_str(settings.rooted.as_deref().expect("rooted value")).expect("JSON");
        let neutral: Value =
            serde_json::from_str(settings.without_root().expect("neutral value")).expect("JSON");
        let members = rooted.as_object().expect("object");
        assert_eq!(members.values().collect::<Vec<_>>(), [&neutral]);
    }

    #[test]
    fn both_values_hold_the_name_of_a_local_socket_and_not_its_path() {
        let application = SettingsFile::loaded(
            r#"{"outgoing":{"sockets":{"engine":{"path":"/run/private-place.sock"}}}}"#,
        );
        let mut command = tokio::process::Command::new("unused");
        HandlerSettings::of(&application).apply(&mut command);
        let values = command.as_std().get_envs().filter_map(|(_, value)| value);
        let texts: Vec<&str> = values.filter_map(std::ffi::OsStr::to_str).collect();
        assert_eq!(texts.len(), 2);
        assert!(texts.iter().all(|text| text.contains("engine")));
        assert!(!texts.iter().any(|text| text.contains("private-place")));
    }

    #[test]
    fn empty_settings_set_neither_name() {
        let application = SettingsFile::loaded("{}");
        let settings = HandlerSettings::of(&application);
        assert_eq!(settings.rooted, None);
        assert_eq!(settings.without_root(), None);
    }
}
