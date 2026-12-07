use std::path::{Path, PathBuf};

pub struct PublishedFiles;

impl PublishedFiles {
    pub fn folder(relative: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../website/content")
            .join(relative)
    }
}
