use kyckr::KyckrCode;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct OldSettingNames;

impl OldSettingNames {
    const CODE: u16 = 2242;
    const FAMILY: &'static str = "YON_HANDLERS_";
    const REALM: &'static str = "YON_";
    const WORD_SEPARATOR: &'static str = "_";
    const PROPERTY_SEPARATOR: &'static str = ".";
    const LIST_SEPARATOR: &'static str = ", ";
    const NAME_END: char = '=';
    const SECRETS_FILE: &'static str = ".env";
    const SETTINGS_FOLDER: &'static str = "server";
    const SETTINGS_START: &'static str = "application";
    const SETTINGS_EXTENSION: &'static str = "json";

    pub fn warn(project: &Path) {
        Self::print(&Self::unused(project));
    }

    fn unused(project: &Path) -> BTreeSet<String> {
        let settings = Self::settings_text(project);
        let mut names = Self::process_names();
        names.extend(Self::file_names(project));
        names.retain(|name| !settings.contains(&Self::placeholder(name)));
        names
    }

    fn print(names: &BTreeSet<String>) {
        if !names.is_empty() {
            eprintln!("{}", Self::line(names));
        }
    }

    fn line(names: &BTreeSet<String>) -> String {
        let old: Vec<&str> = names.iter().map(String::as_str).collect();
        let properties: Vec<String> = names.iter().map(|name| Self::property(name)).collect();
        format!(
            "warning[{}]: kyckr does not read {} from .env or the environment. Set {} in server/application.json.",
            KyckrCode::from_number(Self::CODE),
            old.join(Self::LIST_SEPARATOR),
            properties.join(Self::LIST_SEPARATOR)
        )
    }

    fn property(name: &str) -> String {
        name.trim_start_matches(Self::REALM)
            .to_ascii_lowercase()
            .replace(Self::WORD_SEPARATOR, Self::PROPERTY_SEPARATOR)
    }

    fn placeholder(name: &str) -> String {
        format!("${{{name}}}")
    }

    fn process_names() -> BTreeSet<String> {
        std::env::vars_os()
            .map(|(name, _)| name)
            .filter_map(Self::readable)
            .filter(|name| Self::in_family(name))
            .collect()
    }

    fn readable(name: OsString) -> Option<String> {
        name.into_string().ok()
    }

    fn file_names(project: &Path) -> BTreeSet<String> {
        Self::text(&project.join(Self::SECRETS_FILE))
            .lines()
            .filter_map(|line| line.split_once(Self::NAME_END))
            .map(|(name, _)| name.trim().to_owned())
            .filter(|name| Self::in_family(name))
            .collect()
    }

    fn in_family(name: &str) -> bool {
        name.starts_with(Self::FAMILY)
    }

    fn settings_text(project: &Path) -> String {
        Self::settings_files(&project.join(Self::SETTINGS_FOLDER))
            .iter()
            .map(|path| Self::text(path))
            .collect()
    }

    fn settings_files(folder: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| Self::is_settings_file(path))
            .collect()
    }

    fn is_settings_file(path: &Path) -> bool {
        let named = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(Self::SETTINGS_START));
        let kind = path
            .extension()
            .is_some_and(|kind| kind == Self::SETTINGS_EXTENSION);
        [named, kind] == [true, true]
    }

    fn text(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
}
