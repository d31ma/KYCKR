use std::collections::hash_map::RandomState;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::hash::BuildHasher;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct BodyFolder {
    run: PathBuf,
    lock: Option<File>,
}

impl BodyFolder {
    const RUN_PREFIX: &'static str = "run-";
    const LOCK_NAME: &'static str = "lock";

    pub fn start(base: &Path) -> io::Result<Self> {
        Self::remove_old_runs(base)?;
        let run = base.join(format!("{}{}", Self::RUN_PREFIX, Self::random_name()));
        Self::folder_builder().create(&run)?;
        let lock = Self::new_file(&run.join(Self::LOCK_NAME))?;
        lock.lock()?;
        Ok(Self {
            run,
            lock: Some(lock),
        })
    }

    #[must_use]
    pub fn run(&self) -> &Path {
        &self.run
    }

    pub fn create_file(&self) -> io::Result<(File, PathBuf)> {
        let path = self.run.join(Self::random_name());
        let file = Self::new_file(&path)?;
        Ok((file, path))
    }

    fn remove_old_runs(base: &Path) -> io::Result<()> {
        for entry in fs::read_dir(base)? {
            Self::remove_when_stale(&entry?.path());
        }
        Ok(())
    }

    fn remove_when_stale(path: &Path) {
        if !(Self::is_run(path) & Self::lock_is_free(path)) {
            return;
        }
        let _ = fs::remove_dir_all(path);
    }

    fn is_run(path: &Path) -> bool {
        let named = path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(Self::has_run_prefix);
        named & path.is_dir()
    }

    fn has_run_prefix(name: &str) -> bool {
        name.starts_with(Self::RUN_PREFIX)
    }

    fn lock_is_free(path: &Path) -> bool {
        OpenOptions::new()
            .write(true)
            .open(path.join(Self::LOCK_NAME))
            .as_ref()
            .map_or(true, Self::can_lock)
    }

    fn can_lock(file: &File) -> bool {
        file.try_lock().is_ok()
    }

    fn random_name() -> String {
        let first = RandomState::new().hash_one(SystemTime::now());
        let second = RandomState::new().hash_one(SystemTime::now());
        format!("{first:016x}{second:016x}")
    }

    #[cfg(unix)]
    fn folder_builder() -> DirBuilder {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = DirBuilder::new();
        builder.mode(0o700);
        builder
    }

    #[cfg(not(unix))]
    fn folder_builder() -> DirBuilder {
        DirBuilder::new()
    }

    #[cfg(unix)]
    fn new_file(path: &Path) -> io::Result<File> {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    }

    #[cfg(not(unix))]
    fn new_file(path: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }
}

impl Drop for BodyFolder {
    fn drop(&mut self) {
        self.lock.take();
        let _ = fs::remove_dir_all(&self.run);
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BodyFolder;

    #[test]
    fn start_removes_an_old_run_but_not_a_live_one() {
        let base = tempfile::tempdir().expect("base");
        let live = BodyFolder::start(base.path()).expect("live");
        let old = base.path().join("run-old");
        std::fs::create_dir(&old).expect("old");
        std::fs::write(old.join("lock"), "").expect("old lock");
        let other = base.path().join("keep-me");
        std::fs::create_dir(&other).expect("other");
        let second = BodyFolder::start(base.path()).expect("second");
        assert!(!old.exists());
        assert!(live.run().exists());
        assert!(second.run().exists());
        assert!(other.exists());
    }

    #[test]
    fn a_stopped_run_removes_its_folder() {
        let base = tempfile::tempdir().expect("base");
        let run = BodyFolder::start(base.path()).expect("run");
        let path = run.run().to_path_buf();
        drop(run);
        assert!(!path.exists());
    }

    #[test]
    fn two_files_get_different_names() {
        let base = tempfile::tempdir().expect("base");
        let run = BodyFolder::start(base.path()).expect("run");
        let (_, first) = run.create_file().expect("first");
        let (_, second) = run.create_file().expect("second");
        assert_ne!(first, second);
    }

    #[cfg(unix)]
    #[test]
    fn the_run_folder_is_0700_and_a_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().expect("base");
        let run = BodyFolder::start(base.path()).expect("run");
        let (_, file) = run.create_file().expect("file");
        let folder_mode = std::fs::metadata(run.run())
            .expect("folder")
            .permissions()
            .mode();
        let file_mode = std::fs::metadata(file).expect("file").permissions().mode();
        assert_eq!(folder_mode & 0o777, 0o700);
        assert_eq!(file_mode & 0o777, 0o600);
    }
}
