use std::fs::DirEntry;
use std::io;
use std::path::{Path, PathBuf};

pub struct RepositoryFiles;

impl RepositoryFiles {
    const READERS: usize = 16;

    pub fn under(folder: &Path, keep: fn(&Path) -> bool) -> Result<Vec<PathBuf>, io::Error> {
        let mut files = Vec::new();
        let mut folders = vec![folder.to_path_buf()];
        while !folders.is_empty() {
            let (inner_folders, inner_files) = Self::level(&folders, keep)?;
            files.extend(inner_files);
            folders = inner_folders;
        }
        files.sort();
        Ok(files)
    }

    pub fn read_each<T: Send>(paths: &[PathBuf], read: impl Fn(&Path) -> T + Sync) -> Vec<T> {
        let share = paths.len().div_ceil(Self::READERS).max(1);
        let read = &read;
        std::thread::scope(|scope| {
            let readers: Vec<_> = paths
                .chunks(share)
                .map(|part| {
                    scope.spawn(move || part.iter().map(|path| read(path)).collect::<Vec<T>>())
                })
                .collect();
            readers
                .into_iter()
                .flat_map(|reader| {
                    reader
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        })
    }

    fn level(
        folders: &[PathBuf],
        keep: fn(&Path) -> bool,
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>), io::Error> {
        let mut level = (Vec::new(), Vec::new());
        for listing in Self::read_each(folders, |folder| Self::listing(folder, keep)) {
            let (inner_folders, files) = listing?;
            level.0.extend(inner_folders);
            level.1.extend(files);
        }
        Ok(level)
    }

    fn listing(
        folder: &Path,
        keep: fn(&Path) -> bool,
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>), io::Error> {
        let mut entries = std::fs::read_dir(folder)?.collect::<Result<Vec<DirEntry>, _>>()?;
        entries.retain(|entry| keep(&entry.path()));
        let (folders, files): (Vec<DirEntry>, Vec<DirEntry>) =
            entries.into_iter().partition(Self::is_folder);
        Ok((
            folders.iter().map(DirEntry::path).collect(),
            files.iter().map(DirEntry::path).collect(),
        ))
    }

    fn is_folder(entry: &DirEntry) -> bool {
        entry.file_type().map_or_else(
            |_| entry.path().is_dir(),
            |kind| kind.is_dir() || (kind.is_symlink() && entry.path().is_dir()),
        )
    }
}
