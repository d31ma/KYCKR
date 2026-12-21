use super::{JobFailure, JobRecord};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use yckr_core::failure::Failure;

pub struct RecordFile;

impl RecordFile {
    const EXTENSION: &'static str = "json";
    const PART_EXTENSION: &'static str = "part";

    pub fn write(folder: &Path, record: &JobRecord) -> Result<(), Failure> {
        let path = Self::path(folder, &record.id);
        let part = path.with_extension(Self::PART_EXTENSION);
        let bytes = record.to_value().to_string();
        Self::write_part(&part, bytes.as_bytes())
            .map_err(|error| JobFailure::folder(&part, &error))?;
        fs::rename(&part, &path).map_err(|error| JobFailure::folder(&path, &error))?;
        Self::sync_folder(folder).map_err(|error| JobFailure::folder(folder, &error))
    }

    pub fn read_all(folder: &Path) -> Result<Vec<JobRecord>, Failure> {
        let entries = fs::read_dir(folder).map_err(|error| JobFailure::folder(folder, &error))?;
        Ok(entries
            .filter_map(Result::ok)
            .filter_map(|entry| Self::read_one(&entry.path()))
            .collect())
    }

    pub fn remove(folder: &Path, id: &str) -> Result<(), Failure> {
        let path = Self::path(folder, id);
        fs::remove_file(&path).map_err(|error| JobFailure::folder(&path, &error))
    }

    fn path(folder: &Path, id: &str) -> PathBuf {
        folder.join(id).with_extension(Self::EXTENSION)
    }

    fn read_one(path: &Path) -> Option<JobRecord> {
        Self::is_record(path).then_some(())?;
        let bytes = fs::read(path).ok()?;
        let value = serde_json::from_slice(&bytes).ok()?;
        JobRecord::from_value(&value)
    }

    fn is_record(path: &Path) -> bool {
        path.extension() == Some(OsStr::new(Self::EXTENSION))
    }

    fn write_part(part: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = File::create(part)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    #[cfg(unix)]
    fn sync_folder(folder: &Path) -> std::io::Result<()> {
        File::open(folder)?.sync_all()
    }

    #[cfg(not(unix))]
    fn sync_folder(folder: &Path) -> std::io::Result<()> {
        fs::metadata(folder).map(|_| ())
    }
}
