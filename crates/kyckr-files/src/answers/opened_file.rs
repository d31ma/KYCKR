use super::FileRefusal;
use cap_std::ambient_authority;
use cap_std::fs::{Dir, Metadata};
use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

pub struct OpenedFile {
    pub file: File,
    pub length: u64,
    pub modified: Duration,
}

impl OpenedFile {
    pub fn open(folder: &Path, relative: &Path) -> Result<Self, FileRefusal> {
        let root = Self::open_root(folder)?;
        Self::check_regular(&Self::look(&root, relative)?)?;
        let file = Self::open_inside(&root, relative)?;
        let metadata = Self::read_metadata(&file)?;
        Self::check_regular(&metadata)?;
        Ok(Self {
            length: metadata.len(),
            modified: Self::modified(&metadata),
            file: file.into_std(),
        })
    }

    fn open_root(folder: &Path) -> Result<Dir, FileRefusal> {
        Dir::open_ambient_dir(folder, ambient_authority())
            .map_err(|_| FileRefusal::because("the named folder cannot be opened"))
    }

    fn look(root: &Dir, relative: &Path) -> Result<Metadata, FileRefusal> {
        root.metadata(relative).map_err(|_| {
            FileRefusal::because("the file is missing or leads out of the named folder")
        })
    }

    fn open_inside(root: &Dir, relative: &Path) -> Result<cap_std::fs::File, FileRefusal> {
        root.open(relative)
            .map_err(|_| FileRefusal::because("the file cannot be opened inside the named folder"))
    }

    fn read_metadata(file: &cap_std::fs::File) -> Result<Metadata, FileRefusal> {
        file.metadata()
            .map_err(|_| FileRefusal::because("the open file cannot be inspected"))
    }

    fn check_regular(metadata: &Metadata) -> Result<(), FileRefusal> {
        if metadata.is_file() {
            return Ok(());
        }
        Err(FileRefusal::because(
            "the path is a folder, a device or a pipe, not a regular file",
        ))
    }

    fn modified(metadata: &Metadata) -> Duration {
        metadata
            .modified()
            .map_or(SystemTime::UNIX_EPOCH, cap_std::time::SystemTime::into_std)
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
    }
}
