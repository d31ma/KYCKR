use crate::product_info::ProductInfo;
use dyckr_cli::CliFailure;
use kyckr::KyckrCode;
use kyckr::{BackendSecret, Failure};
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use yckr_serve::backend_record::BackendRecord;
use yckr_serve::key_file::KeyFile;
use yckr_serve::rendezvous_folder::RendezvousFolder;
use yckr_serve::rendezvous_lock::RendezvousLock;

pub enum BackendAccess {
    Rendezvous {
        folder: RendezvousFolder,
        _lock: RendezvousLock,
    },
    KeyFile,
}

impl BackendAccess {
    const REFUSED: u16 = 1302;
    const KEY_FILE_HELP: &'static str =
        "Give the key file mode 0600 and one secret: 32 random bytes in base64url without padding.";
    const FOLDER_HELP: &'static str =
        "Check that HOME (LOCALAPPDATA on Windows) names a folder you can write.";
    const RUNNING_HELP: &'static str =
        "Stop the running backend, or use it: a frontend finds it through the rendezvous file.";

    pub fn open(project: &Path, key_file: Option<&Path>) -> Result<(Self, BackendSecret), Failure> {
        Self::chosen(project, key_file)
    }

    pub fn publish(&self, address: SocketAddr, secret: &BackendSecret) -> Result<(), Failure> {
        self.write_record(address, secret)
    }

    pub fn withdraw(&self) -> Result<(), Failure> {
        self.remove_record()
    }

    fn chosen(project: &Path, key_file: Option<&Path>) -> Result<(Self, BackendSecret), Failure> {
        match key_file {
            Some(path) => Self::keyed(path),
            None => Self::rendezvous(project),
        }
    }

    fn keyed(path: &Path) -> Result<(Self, BackendSecret), Failure> {
        let secret = KeyFile::read(path).map_err(|error| Self::key_file_failure(path, &error))?;
        Ok((Self::KeyFile, secret))
    }

    fn rendezvous(project: &Path) -> Result<(Self, BackendSecret), Failure> {
        let folder =
            RendezvousFolder::for_project(project).map_err(|error| Self::folder_failure(&error))?;
        let lock = Self::take_lock(&folder, project)?;
        let secret = BackendSecret::fresh()?;
        Ok((
            Self::Rendezvous {
                folder,
                _lock: lock,
            },
            secret,
        ))
    }

    fn take_lock(folder: &RendezvousFolder, project: &Path) -> Result<RendezvousLock, Failure> {
        let taken = folder
            .lock()
            .map_err(|error| Self::folder_failure(&error))?;
        taken.ok_or_else(|| Self::already_running(folder, project))
    }

    fn already_running(folder: &RendezvousFolder, project: &Path) -> Failure {
        let owner = BackendRecord::read(folder)
            .ok()
            .flatten()
            .map_or_else(String::new, |record| format!(" (pid {})", record.pid));
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!(
                "a kyckr backend already runs for {}{owner}",
                project.display()
            ),
            Self::RUNNING_HELP,
        )
    }

    fn write_record(&self, address: SocketAddr, secret: &BackendSecret) -> Result<(), Failure> {
        match self {
            Self::Rendezvous { folder, .. } => {
                BackendRecord::new(&ProductInfo::identity(), address.to_string(), secret)
                    .write(folder)
                    .map_err(|error| Self::folder_failure(&error))
            }
            Self::KeyFile => Ok(()),
        }
    }

    fn remove_record(&self) -> Result<(), Failure> {
        match self {
            Self::Rendezvous { folder, .. } => {
                BackendRecord::remove(folder).map_err(|error| Self::folder_failure(&error))
            }
            Self::KeyFile => Ok(()),
        }
    }

    fn key_file_failure(path: &Path, error: &io::Error) -> Failure {
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!("The key file {} was refused: {error}", path.display()),
            Self::KEY_FILE_HELP,
        )
    }

    fn folder_failure(error: &io::Error) -> Failure {
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!("The rendezvous folder cannot be used: {error}"),
            Self::FOLDER_HELP,
        )
    }
}
