use std::path::Path;

pub trait DiskSpace: Send + Sync {
    fn available(&self, folder: &Path) -> std::io::Result<u64>;
}
