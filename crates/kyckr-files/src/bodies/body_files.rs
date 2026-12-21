use super::{
    BodyFile, BodyFileReceiver, BodyFileSettings, BodyFolder, BodyRefusal, BodySpace, DiskSpace,
};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct BodyFiles {
    folder: Arc<BodyFolder>,
    space: Arc<BodySpace>,
    disk: Box<dyn DiskSpace>,
    max_bytes: u64,
    free_bytes: u64,
    idle: Duration,
    slowest_bytes: u64,
}

impl BodyFiles {
    pub const STEP: u64 = 64 << 20;

    pub fn start(settings: &BodyFileSettings, disk: Box<dyn DiskSpace>) -> io::Result<Arc<Self>> {
        let base = settings.folder.clone().ok_or_else(Self::no_folder)?;
        Ok(Arc::new(Self {
            folder: Arc::new(BodyFolder::start(&base)?),
            space: Arc::new(BodySpace::new(settings.most_at_once, settings.total_bytes)),
            disk,
            max_bytes: settings.max_bytes,
            free_bytes: settings.free_bytes,
            idle: settings.idle,
            slowest_bytes: settings.slowest_bytes,
        }))
    }

    pub fn receive(
        self: &Arc<Self>,
        length: Option<u64>,
        now: Instant,
    ) -> Result<BodyFileReceiver, BodyRefusal> {
        self.check_length(length)?;
        let ticket = self.space.take(self.first_reservation(length))?;
        self.check_room(self.available_when(true)?)?;
        let (file, path) = self.folder.create_file().map_err(BodyRefusal::failed)?;
        let guard = BodyFile::new(path, ticket, Arc::clone(&self.folder));
        Ok(BodyFileReceiver::new(Arc::clone(self), file, guard, now).expecting(length))
    }

    #[must_use]
    pub fn space(&self) -> &BodySpace {
        &self.space
    }

    #[must_use]
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    #[must_use]
    pub fn idle(&self) -> Duration {
        self.idle
    }

    #[must_use]
    pub fn slowest_bytes(&self) -> u64 {
        self.slowest_bytes
    }

    #[must_use]
    pub fn run(&self) -> PathBuf {
        self.folder.run().to_path_buf()
    }

    pub fn available_when(&self, due: bool) -> Result<u64, BodyRefusal> {
        self.read_disk_when(due)
    }

    pub fn check_room(&self, available: u64) -> Result<(), BodyRefusal> {
        self.check_room_left(available)
    }

    fn read_disk_when(&self, due: bool) -> Result<u64, BodyRefusal> {
        if !due {
            return Ok(u64::MAX);
        }
        self.disk
            .available(self.folder.run())
            .map_err(BodyRefusal::failed)
    }

    fn check_room_left(&self, available: u64) -> Result<(), BodyRefusal> {
        if available.saturating_sub(Self::STEP) < self.free_bytes {
            return Err(BodyRefusal::disk_full());
        }
        Ok(())
    }

    fn check_length(&self, length: Option<u64>) -> Result<(), BodyRefusal> {
        if length.unwrap_or(0) > self.max_bytes {
            return Err(BodyRefusal::too_large());
        }
        Ok(())
    }

    fn first_reservation(&self, length: Option<u64>) -> u64 {
        length.unwrap_or(Self::STEP).min(self.max_bytes)
    }

    fn no_folder() -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "handlers.bodyfile.folder is needed to receive a body into a file",
        )
    }
}
