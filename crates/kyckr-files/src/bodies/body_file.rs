use super::{BodyFolder, BodyTicket};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct BodyFile {
    path: PathBuf,
    ticket: BodyTicket,
    folder: Arc<BodyFolder>,
}

impl BodyFile {
    #[must_use]
    pub fn new(path: PathBuf, ticket: BodyTicket, folder: Arc<BodyFolder>) -> Self {
        Self {
            path,
            ticket,
            folder,
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn ticket(&self) -> &BodyTicket {
        &self.ticket
    }

    pub fn ticket_mut(&mut self) -> &mut BodyTicket {
        &mut self.ticket
    }

    #[must_use]
    pub fn folder(&self) -> &BodyFolder {
        &self.folder
    }
}

impl Drop for BodyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
