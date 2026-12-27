#![allow(clippy::expect_used)]

use super::{OwnedSourceRoot, stage_annotated_source};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct GeneratedSource {
    root: Arc<OwnedSourceRoot>,
}

impl GeneratedSource {
    const CONTROLLER: &'static str = "server/controllers/StatusController.js";
    const AUTHORED: &'static str = "class StatusController {}\n";
    const LOWERED: &'static str = "export class Handler {}\n";
    const COMPANION_FILE_PREFIX: &'static str = "._";

    fn new() -> Self {
        let root = OwnedSourceRoot::new_project(Self::CONTROLLER).expect("source root");
        root.stage(
            Path::new(Self::CONTROLLER),
            Self::AUTHORED.as_bytes(),
            Self::CONTROLLER,
        )
        .expect("authored source");
        Self { root }
    }

    fn list_controllers(&self) -> usize {
        let controller = self.root.path().join(Self::CONTROLLER);
        let folder = controller.parent().expect("controllers folder");
        std::fs::read_dir(folder).expect("folder listing").count()
    }

    fn stage(&self) -> PathBuf {
        stage_annotated_source(
            &self.root,
            Path::new(Self::CONTROLLER),
            Self::LOWERED,
            Self::CONTROLLER,
        )
        .expect("generated source")
    }

    fn read(&self, relative: &Path) -> String {
        std::fs::read_to_string(self.root.path().join(relative)).expect("generated text")
    }
}

#[test]
fn a_generated_source_does_not_use_the_macos_companion_file_prefix() {
    let staged = GeneratedSource::new().stage();
    let name = staged
        .file_name()
        .and_then(|name| name.to_str())
        .expect("generated name");
    assert!(
        !name.starts_with(GeneratedSource::COMPANION_FILE_PREFIX),
        "macOS cannot create {name} on a network disk after a folder listing"
    );
}

#[test]
fn a_generated_source_is_staged_twice_after_its_folder_was_listed() {
    let source = GeneratedSource::new();
    assert_eq!(source.list_controllers(), 1);
    let first = source.stage();
    let second = source.stage();
    assert_eq!(first, second);
    assert_eq!(source.read(&first), GeneratedSource::LOWERED);
}
