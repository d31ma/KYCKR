use super::{FileRefusal, FileRoot};
use cap_std::fs::{Dir, Metadata, OpenOptions};
use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

pub struct OpenedFile {
    pub file: File,
    pub length: u64,
    pub modified: Duration,
}

impl OpenedFile {
    pub fn open(root: &FileRoot, relative: &Path) -> Result<Self, FileRefusal> {
        let root = Self::open_root(root)?;
        Self::check_regular(&Self::look(&root, relative)?)?;
        Self::open_checked(&root, relative)
    }

    #[cfg(unix)]
    fn open_root(root: &FileRoot) -> Result<Dir, FileRefusal> {
        if root.mount_later {
            return Self::open_not_link(&root.folder);
        }
        Self::open_ambient(&root.folder)
    }

    #[cfg(not(unix))]
    fn open_root(root: &FileRoot) -> Result<Dir, FileRefusal> {
        Self::open_ambient(&root.folder)
    }

    #[cfg(unix)]
    fn open_not_link(folder: &Path) -> Result<Dir, FileRefusal> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(folder)
            .map_err(|_| Self::root_refusal())?;
        Ok(Dir::from_std_file(file))
    }

    fn open_ambient(folder: &Path) -> Result<Dir, FileRefusal> {
        Dir::open_ambient_dir(folder, cap_std::ambient_authority())
            .map_err(|_| Self::root_refusal())
    }

    fn root_refusal() -> FileRefusal {
        FileRefusal::because("the named folder is missing, is a link or cannot be opened")
    }

    fn look(root: &Dir, relative: &Path) -> Result<Metadata, FileRefusal> {
        root.metadata(relative).map_err(|_| {
            FileRefusal::because("the file is missing or leads out of the named folder")
        })
    }

    pub fn open_checked(root: &Dir, relative: &Path) -> Result<Self, FileRefusal> {
        let file = Self::open_inside(root, relative)?;
        let metadata = Self::read_metadata(&file)?;
        Self::check_regular(&metadata)?;
        Ok(Self {
            length: metadata.len(),
            modified: Self::modified(&metadata),
            file: file.into_std(),
        })
    }

    fn open_inside(root: &Dir, relative: &Path) -> Result<cap_std::fs::File, FileRefusal> {
        root.open_with(relative, &Self::read_options())
            .map_err(|_| FileRefusal::because("the file cannot be opened inside the named folder"))
    }

    #[cfg(unix)]
    fn read_options() -> OpenOptions {
        use cap_std::fs::OpenOptionsExt as _;
        let mut options = OpenOptions::new();
        options.read(true).custom_flags(libc::O_NONBLOCK);
        options
    }

    #[cfg(not(unix))]
    fn read_options() -> OpenOptions {
        let mut options = OpenOptions::new();
        options.read(true);
        options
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
