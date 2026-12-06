use super::{
    AdditionResult, AppFeature, AppName, AppTarget, Choice, ChoiceError, ChoiceList, ClientFiles,
    FeatureFiles, PageFile, ProjectChoices, ProjectFiles, ProjectState, ProjectWriter, RealmChoice,
    ScaffoldFailure, ServerFiles, TacLanguage, YonLanguage,
};
use crate::Failure;
use std::collections::BTreeMap;
use std::path::Path;
use yckr_core::sorted_json::SortedJson;

pub struct ProjectAddition;

impl ProjectAddition {
    const MANIFEST: &'static str = "client/manifest.json";
    const PACKAGE: &'static str = "package.json";
    const SCRIPTS: &'static str = "\"scripts\": {\n";

    pub fn language(
        root: &Path,
        realm: RealmChoice,
        language: &str,
    ) -> Result<AdditionResult, Failure> {
        Self::language_in(root, realm, language)
    }

    pub fn tac_language(root: &Path, language: TacLanguage) -> Result<AdditionResult, Failure> {
        let mut choices = ProjectState::detect(root)?;
        choices.realm = Self::with_client(choices.realm);
        choices.tac.push(language);
        let app_name = Self::app_name(root);
        let javascript_name = AppName::javascript_literal(&app_name);
        let owned = ClientFiles::language_files(language, &javascript_name);
        let tags: Vec<String> = ClientFiles::greeting_tag(language).into_iter().collect();
        let mut result = Self::add(root, choices, &owned, &tags)?;
        result
            .notes
            .extend(Self::add_python_runtime(root, language)?);
        Ok(result)
    }

    pub fn yon_language(root: &Path, language: YonLanguage) -> Result<AdditionResult, Failure> {
        let mut choices = ProjectState::detect(root)?;
        choices.realm = Self::with_server(choices.realm);
        choices.yon.push(language);
        let owned = ServerFiles::language_files(language);
        Self::add(root, choices, &owned, &[])
    }

    pub fn feature(root: &Path, feature: AppFeature) -> Result<AdditionResult, Failure> {
        let mut choices = ProjectState::detect(root)?;
        choices.features.push(feature);
        let choices = choices.checked()?;
        let owned = FeatureFiles::for_features(&[feature], &choices);
        let tags: Vec<String> = ClientFiles::feature_tag(feature)
            .filter(|_| choices.realm.has_client())
            .into_iter()
            .collect();
        let mut result = Self::add(root, choices, &owned, &tags)?;
        result.notes.extend(Self::add_datasource(root, feature)?);
        Ok(result)
    }

    pub fn target(root: &Path, target: AppTarget) -> Result<AdditionResult, Failure> {
        let mut choices = ProjectState::detect(root)?;
        choices.targets.push(target);
        let choices = choices.checked()?;
        let mut notes = Self::add_target_script(root, target)?;
        notes.extend(Self::add_app_origin(root, target)?);
        Ok(AdditionResult {
            choices,
            written: Vec::new(),
            notes,
        })
    }

    fn language_in(
        root: &Path,
        realm: RealmChoice,
        language: &str,
    ) -> Result<AdditionResult, Failure> {
        match realm {
            RealmChoice::Client => {
                Self::tac_language(root, ChoiceList::one(language, "Tac language")?)
            }
            RealmChoice::Server => {
                Self::yon_language(root, ChoiceList::one(language, "Yon language")?)
            }
            RealmChoice::Both => Err(ChoiceError::conflict(
                String::from("A language belongs to one realm."),
                "Write client for a Tac language or server for a Yon language, for example: yckr --kw add language server py",
            )),
        }
    }

    fn add(
        root: &Path,
        choices: ProjectChoices,
        owned: &[(String, String)],
        tags: &[String],
    ) -> Result<AdditionResult, Failure> {
        let choices = choices.checked()?;
        Self::refuse_existing(root, owned)?;
        let mut files: BTreeMap<String, String> = Self::missing_base_files(root, &choices);
        files.extend(owned.iter().cloned());
        let written: Vec<String> = files.keys().cloned().collect();
        ProjectWriter::write_all(root, &files, root)?;
        let notes = tags
            .iter()
            .filter_map(|tag| Self::place_component(root, tag))
            .collect();
        Ok(AdditionResult {
            choices,
            written,
            notes,
        })
    }

    fn missing_base_files(root: &Path, choices: &ProjectChoices) -> BTreeMap<String, String> {
        let base_choices = ProjectChoices {
            tac: Vec::new(),
            yon: Vec::new(),
            features: Vec::new(),
            ..choices.clone()
        };
        let mut files = ProjectFiles::for_choices(&Self::app_name(root), &base_choices);
        files.retain(|path, _| !root.join(path).exists());
        files
    }

    fn refuse_existing(root: &Path, owned: &[(String, String)]) -> Result<(), Failure> {
        let existing = owned
            .iter()
            .map(|(path, _)| root.join(path))
            .find(|path| path.exists());
        existing.map_or(Ok(()), |path| Err(ScaffoldFailure::existing_file(&path)))
    }

    fn place_component(root: &Path, tag: &str) -> Option<String> {
        let page_path = root.join(PageFile::PATH);
        let page = std::fs::read_to_string(&page_path).unwrap_or_default();
        let changed = PageFile::with_component(&page, tag);
        Self::write_page(&page_path, changed, tag)
    }

    fn write_page(page_path: &Path, changed: Option<String>, tag: &str) -> Option<String> {
        let written = changed.is_some_and(|text| std::fs::write(page_path, text).is_ok());
        (!written).then(|| format!("Place {} in one of your pages.", PageFile::line(tag).trim()))
    }

    fn add_datasource(root: &Path, feature: AppFeature) -> Result<Option<String>, Failure> {
        if feature != AppFeature::Storage {
            return Ok(None);
        }
        Self::write_datasource(root)
    }

    fn write_datasource(root: &Path) -> Result<Option<String>, Failure> {
        let path = root.join(ServerFiles::APPLICATION);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut settings: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({}));
        let datasource = serde_json::json!({ "driver": "sqlite", "url": "sqlite::memory:" });
        let added = Self::insert_missing(&mut settings, "datasource", datasource);
        let pretty =
            serde_json::to_string_pretty(&SortedJson::value(&settings)).unwrap_or_default();
        ScaffoldFailure::checked(std::fs::write(&path, format!("{pretty}\n")), &path)?;
        Ok(added.then(|| {
            String::from("server/application.json now names the in-memory SQLite datasource.")
        }))
    }

    fn add_python_runtime(root: &Path, language: TacLanguage) -> Result<Option<String>, Failure> {
        if language != TacLanguage::Python {
            return Ok(None);
        }
        Self::write_python_runtime(root)
    }

    fn write_python_runtime(root: &Path) -> Result<Option<String>, Failure> {
        let path = root.join(Self::MANIFEST);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut manifest: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&text).unwrap_or_default();
        let tac = manifest
            .entry("tac")
            .or_insert_with(|| serde_json::json!({}));
        let added = Self::insert_missing(tac, "python", ClientFiles::python_runtime());
        let pretty = serde_json::to_string_pretty(&SortedJson::map(&manifest)).unwrap_or_default();
        ScaffoldFailure::checked(std::fs::write(&path, format!("{pretty}\n")), &path)?;
        Ok(added.then(|| {
            String::from(
                "client/manifest.json now selects the pinned Pyodide runtime for Python services.",
            )
        }))
    }

    fn insert_missing(
        settings: &mut serde_json::Value,
        key: &str,
        value: serde_json::Value,
    ) -> bool {
        let Some(object) = settings.as_object_mut() else {
            return false;
        };
        let missing = !object.contains_key(key);
        object.entry(key).or_insert(value);
        missing
    }

    fn add_app_origin(root: &Path, target: AppTarget) -> Result<Option<String>, Failure> {
        let path = root.join(ServerFiles::APPLICATION);
        let text = std::fs::read_to_string(&path).ok();
        text.zip(target.app_origin())
            .map(|(text, origin)| Self::write_app_origin(&path, target, &text, origin))
            .transpose()
            .map(Option::flatten)
    }

    fn write_app_origin(
        path: &Path,
        target: AppTarget,
        text: &str,
        origin: &str,
    ) -> Result<Option<String>, Failure> {
        serde_json::from_str::<serde_json::Value>(text).map_or_else(
            |_| Ok(Some(Self::origin_note(target, origin, "Add"))),
            |settings| Self::save_app_origin(path, target, settings, origin),
        )
    }

    fn save_app_origin(
        path: &Path,
        target: AppTarget,
        mut settings: serde_json::Value,
        origin: &str,
    ) -> Result<Option<String>, Failure> {
        if !Self::insert_origin(&mut settings, origin) {
            return Ok(None);
        }
        let pretty =
            serde_json::to_string_pretty(&SortedJson::value(&settings)).unwrap_or_default();
        ScaffoldFailure::checked(std::fs::write(path, format!("{pretty}\n")), path)?;
        Ok(Some(Self::origin_note(target, origin, "Added")))
    }

    fn insert_origin(settings: &mut serde_json::Value, origin: &str) -> bool {
        settings
            .as_object_mut()
            .map(|settings| {
                settings
                    .entry("server")
                    .or_insert_with(|| serde_json::json!({}))
            })
            .and_then(serde_json::Value::as_object_mut)
            .map(|server| {
                server
                    .entry("origins")
                    .or_insert_with(|| serde_json::json!([]))
            })
            .and_then(serde_json::Value::as_array_mut)
            .is_some_and(|origins| Self::push_missing(origins, origin))
    }

    fn push_missing(origins: &mut Vec<serde_json::Value>, origin: &str) -> bool {
        let missing = !origins.iter().any(|listed| listed == origin);
        if missing {
            origins.push(serde_json::Value::from(origin));
        }
        missing
    }

    fn origin_note(target: AppTarget, origin: &str, verb: &str) -> String {
        format!(
            "{verb} {origin} to server.origins in server/application.json so the {} app may call Yon. Set tac.yon.origin in client/manifest.json to the https origin where Yon runs (ADR 0103).",
            target.flag_name()
        )
    }

    fn add_target_script(root: &Path, target: AppTarget) -> Result<Vec<String>, Failure> {
        let path = root.join(Self::PACKAGE);
        let package = std::fs::read_to_string(&path).unwrap_or_default();
        let changed = Self::with_script(&package, target);
        changed.map_or_else(
            || {
                Ok(vec![format!(
                    "Build this target with: yckr --kw bundle --target {}",
                    target.flag_name()
                )])
            },
            |text| {
                ScaffoldFailure::checked(std::fs::write(&path, text), &path).map(|()| Vec::new())
            },
        )
    }

    fn with_script(package: &str, target: AppTarget) -> Option<String> {
        let script = target.bundle_script();
        let place = package.find(Self::SCRIPTS)? + Self::SCRIPTS.len();
        let needed = [target.is_native(), !package.contains(script.trim())] == [true, true];
        needed.then(|| format!("{}{script}{}", &package[..place], &package[place..]))
    }

    fn app_name(root: &Path) -> String {
        let manifest = std::fs::read_to_string(root.join(Self::MANIFEST)).unwrap_or_default();
        let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap_or_default();
        parsed["name"].as_str().map_or_else(
            || AppName::validated(None, root).unwrap_or_default(),
            String::from,
        )
    }

    fn with_client(realm: RealmChoice) -> RealmChoice {
        if realm.has_client() {
            return realm;
        }
        RealmChoice::Both
    }

    fn with_server(realm: RealmChoice) -> RealmChoice {
        if realm.has_server() {
            return realm;
        }
        RealmChoice::Both
    }
}
