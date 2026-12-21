use super::{BodyRefusal, BodySpace};
use std::sync::Arc;

pub struct BodyTicket {
    space: Arc<BodySpace>,
    bytes: u64,
}

impl BodyTicket {
    #[must_use]
    pub fn new(space: Arc<BodySpace>, bytes: u64) -> Self {
        Self { space, bytes }
    }

    #[must_use]
    pub fn reserved(&self) -> u64 {
        self.bytes
    }

    pub fn grow(&mut self, bytes: u64) -> Result<(), BodyRefusal> {
        self.space.grow(bytes)?;
        self.bytes += bytes;
        Ok(())
    }
}

impl Drop for BodyTicket {
    fn drop(&mut self) {
        self.space.give_back(1, self.bytes);
    }
}
