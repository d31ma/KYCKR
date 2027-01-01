use super::JobFailure;
use std::fs::{File, OpenOptions, TryLockError};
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
        file.try_lock()
            .map_err(|error| Self::refusal(folder, &error))?;
        Ok(file)
    }

    fn refusal(folder: &Path, error: &TryLockError) -> Failure {
        match error {
            TryLockError::WouldBlock => JobFailure::taken(folder),
            TryLockError::Error(system) => JobFailure::not_locked(folder, system),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FolderLock;
    use std::fs::TryLockError;
    use std::io;
    use std::path::Path;

    #[test]
    fn a_held_lock_names_another_server() {
        let text = FolderLock::refusal(Path::new("jobs"), &TryLockError::WouldBlock).to_string();
        assert!(text.contains("KY2231"), "{text}");
        assert!(text.contains("used by another server"), "{text}");
    }

    #[test]
    fn another_lock_error_shows_the_system_error() {
        let system = io::Error::other("no locks available");
        let text = FolderLock::refusal(Path::new("jobs"), &TryLockError::Error(system)).to_string();
        assert!(text.contains("KY2232"), "{text}");
        assert!(text.contains("no locks available"), "{text}");
        assert!(!text.contains("another server"), "{text}");
    }
}
