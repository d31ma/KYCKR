use super::DiskSpace;
use std::path::Path;

pub struct FreeSpace;

impl FreeSpace {
    pub fn available(folder: &Path) -> std::io::Result<u64> {
        std::fs::metadata(folder)?;
        fs4::available_space(folder)
    }
}

impl DiskSpace for FreeSpace {
    fn available(&self, folder: &Path) -> std::io::Result<u64> {
        Self::available(folder)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::FreeSpace;

    #[test]
    fn a_real_folder_has_free_space() {
        let folder = tempfile::tempdir().expect("folder");
        assert!(FreeSpace::available(folder.path()).expect("free space") > 0);
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let folder = tempfile::tempdir().expect("folder");
        assert!(FreeSpace::available(&folder.path().join("missing")).is_err());
    }
}
