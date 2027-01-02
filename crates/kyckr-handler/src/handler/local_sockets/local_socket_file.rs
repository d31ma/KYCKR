use super::LocalSocketFailure;
use crate::Failure;
use std::path::Path;

pub(super) struct LocalSocketFile;

#[cfg(unix)]
impl LocalSocketFile {
    const UNREADABLE: &'static str = "names a path that the server cannot read";
    const NOT_SOCKET: &'static str = "must name a socket, not a link or another kind of file";
    const OTHER_OWNER: &'static str = "must name a socket that belongs to the user of the server";

    pub(super) fn check(path: &Path) -> Result<(), Failure> {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) => Self::check_metadata(&metadata),
            Err(error) => Self::check_missing(&error),
        }
    }

    fn check_missing(error: &std::io::Error) -> Result<(), Failure> {
        if error.kind() == std::io::ErrorKind::NotFound {
            return Ok(());
        }
        Err(LocalSocketFailure::declaration(Self::UNREADABLE))
    }

    fn check_metadata(metadata: &std::fs::Metadata) -> Result<(), Failure> {
        use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
        Self::check_kind(metadata.file_type().is_socket())?;
        Self::check_owner(metadata.uid(), rustix::process::geteuid().as_raw())
    }

    fn check_kind(socket: bool) -> Result<(), Failure> {
        if !socket {
            return Err(LocalSocketFailure::declaration(Self::NOT_SOCKET));
        }
        Ok(())
    }

    pub(super) fn check_owner(owner: u32, user: u32) -> Result<(), Failure> {
        if owner != user {
            return Err(LocalSocketFailure::declaration(Self::OTHER_OWNER));
        }
        Ok(())
    }
}

#[cfg(not(unix))]
impl LocalSocketFile {
    const NOT_SUPPORTED: &'static str = "works on macOS and Linux only";

    pub(super) fn check(_path: &Path) -> Result<(), Failure> {
        Err(LocalSocketFailure::declaration(Self::NOT_SUPPORTED))
    }
}
