use super::JobFailure;
use std::fs::{File, OpenOptions};
use std::path::Path;
use yckr_core::failure::Failure;

pub struct FolderLock;

impl FolderLock {
    const FILE: &'static str = "server.lock";

    pub fn take(folder: &Path) -> Result<File, Failure> {
        let path = folder.join(Self::FILE);
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| JobFailure::folder(&path, &error))?;
        file.try_lock().map_err(|_| JobFailure::taken(folder))?;
        Ok(file)
    }
}
