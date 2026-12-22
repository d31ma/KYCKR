use super::FileRoot;
use crate::settings::SettingFailure;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use yckr_core::failure::Failure;

pub struct FileRoots {
    roots: BTreeMap<String, FileRoot>,
}

impl FileRoots {
    const POINTER: &'static str = "/yon/handlers/files";
    const PROPERTY: &'static str = "handlers.files";

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        let entries = document
            .pointer(Self::POINTER)
            .map_or(Ok(Map::new()), Self::entries)?;
        Ok(Self {
            roots: Self::read_all(&entries)?,
        })
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&FileRoot> {
        self.roots.get(name)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    fn entries(value: &Value) -> Result<Map<String, Value>, Failure> {
        value.as_object().cloned().ok_or_else(|| {
            SettingFailure::build(
                FileRoot::CODE,
                Self::PROPERTY,
                "must be an object of named folders.",
            )
        })
    }

    fn read_all(entries: &Map<String, Value>) -> Result<BTreeMap<String, FileRoot>, Failure> {
        let mut roots = BTreeMap::new();
        for (name, entry) in entries {
            roots.insert(name.clone(), FileRoot::from_entry(name, entry)?);
        }
        Ok(roots)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::FileRoots;
    use serde_json::{Value, json};

    fn document(files: &Value) -> Value {
        json!({ "yon": { "handlers": { "files": files } } })
    }

    fn refused(files: &Value) -> String {
        let text = FileRoots::from_document(&document(files))
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("KY2211"), "{text}");
        text
    }

    #[test]
    fn no_setting_means_no_roots() {
        assert!(
            FileRoots::from_document(&json!({}))
                .expect("roots")
                .is_empty()
        );
    }

    #[test]
    fn a_named_root_is_read_with_inline_false_by_default() {
        let folder = tempfile::tempdir().expect("folder");
        let text = folder.path().to_str().expect("text");
        let roots = FileRoots::from_document(&document(&json!({ "media2": { "folder": text } })))
            .expect("roots");
        let root = roots.get("media2").expect("media2");
        assert_eq!(root.folder, folder.path());
        assert!(!root.inline);
        assert!(roots.get("other").is_none());
    }

    #[test]
    fn a_name_with_capitals_is_refused() {
        let text = refused(&json!({ "Media": { "folder": "/" } }));
        assert!(text.contains("handlers.files.Media"), "{text}");
    }

    #[test]
    fn an_empty_name_is_refused() {
        refused(&json!({ "": { "folder": "/" } }));
    }

    #[test]
    fn a_name_with_a_dash_is_refused() {
        refused(&json!({ "my-media": { "folder": "/" } }));
    }

    #[test]
    fn a_root_without_a_folder_is_refused() {
        let text = refused(&json!({ "media": { "inline": true } }));
        assert!(text.contains("handlers.files.media.folder"), "{text}");
    }

    #[test]
    fn a_relative_folder_is_refused() {
        let text = refused(&json!({ "media": { "folder": "media" } }));
        assert!(text.contains("absolute"), "{text}");
    }

    #[test]
    fn inline_text_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().to_str().expect("text");
        let text = refused(&json!({ "media": { "folder": path, "inline": "yes" } }));
        assert!(text.contains("handlers.files.media.inline"), "{text}");
    }

    #[test]
    fn a_list_is_refused() {
        refused(&json!(["/"]));
    }

    #[test]
    fn active_types_are_off_by_default_and_read_when_set() {
        let folder = tempfile::tempdir().expect("folder");
        let text = folder.path().to_str().expect("text");
        let roots = FileRoots::from_document(&document(&json!({
            "plain": { "folder": text },
            "pages": { "folder": text, "activetypes": true },
        })))
        .expect("roots");
        assert!(!roots.get("plain").expect("plain").active_types);
        assert!(roots.get("pages").expect("pages").active_types);
    }

    #[test]
    fn active_types_text_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().to_str().expect("text");
        let text = refused(&json!({ "media": { "folder": path, "activetypes": "yes" } }));
        assert!(text.contains("handlers.files.media.activetypes"), "{text}");
    }

    #[test]
    fn a_missing_folder_marked_mountlater_is_kept() {
        let parent = tempfile::tempdir().expect("parent");
        let missing = parent.path().join("drive");
        let text = missing.to_str().expect("text");
        let roots = FileRoots::from_document(&document(
            &json!({ "drive": { "folder": text, "mountlater": true } }),
        ))
        .expect("roots");
        assert_eq!(roots.get("drive").expect("drive").folder, missing);
    }

    #[test]
    fn a_missing_folder_without_mountlater_is_refused() {
        let parent = tempfile::tempdir().expect("parent");
        let missing = parent.path().join("drive");
        let text = refused(&json!({ "drive": { "folder": missing.to_str().expect("text") } }));
        assert!(text.contains("exists"), "{text}");
    }

    #[test]
    fn a_mountlater_folder_that_is_a_file_is_refused() {
        let parent = tempfile::tempdir().expect("parent");
        let file = parent.path().join("drive");
        std::fs::write(&file, "x").expect("file");
        let text = refused(
            &json!({ "drive": { "folder": file.to_str().expect("text"), "mountlater": true } }),
        );
        assert!(text.contains("folder"), "{text}");
    }

    #[cfg(unix)]
    #[test]
    fn a_mountlater_folder_that_is_a_link_is_refused() {
        let parent = tempfile::tempdir().expect("parent");
        let link = parent.path().join("drive");
        std::os::unix::fs::symlink(parent.path(), &link).expect("link");
        let text = refused(
            &json!({ "drive": { "folder": link.to_str().expect("text"), "mountlater": true } }),
        );
        assert!(text.contains("link"), "{text}");
    }

    #[test]
    fn mountlater_text_is_refused() {
        let text = refused(&json!({ "drive": { "folder": "/absent-drive", "mountlater": "yes" } }));
        assert!(text.contains("handlers.files.drive.mountlater"), "{text}");
    }
}
