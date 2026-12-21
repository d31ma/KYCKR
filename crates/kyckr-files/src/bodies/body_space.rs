use super::{BodyRefusal, BodyTicket};
use std::sync::{Arc, Mutex, PoisonError};

pub struct BodySpace {
    most_at_once: u64,
    total_bytes: u64,
    used: Mutex<(u64, u64)>,
}

impl BodySpace {
    #[must_use]
    pub fn new(most_at_once: u64, total_bytes: u64) -> Self {
        Self {
            most_at_once,
            total_bytes,
            used: Mutex::new((0, 0)),
        }
    }

    pub fn take(self: &Arc<Self>, bytes: u64) -> Result<BodyTicket, BodyRefusal> {
        self.reserve(1, bytes)?;
        Ok(BodyTicket::new(Arc::clone(self), bytes))
    }

    pub fn grow(&self, bytes: u64) -> Result<(), BodyRefusal> {
        self.reserve(0, bytes)
    }

    pub fn give_back(&self, places: u64, bytes: u64) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.0 = used.0.saturating_sub(places);
        used.1 = used.1.saturating_sub(bytes);
    }

    #[must_use]
    pub fn in_use(&self) -> (u64, u64) {
        *self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reserve(&self, places: u64, bytes: u64) -> Result<(), BodyRefusal> {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.fits(*used, places, bytes) {
            return Err(BodyRefusal::busy());
        }
        used.0 += places;
        used.1 += bytes;
        Ok(())
    }

    fn fits(&self, used: (u64, u64), places: u64, bytes: u64) -> bool {
        (used.0 + places <= self.most_at_once) & (used.1.saturating_add(bytes) <= self.total_bytes)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BodySpace;
    use std::sync::Arc;

    #[test]
    fn a_place_is_refused_when_all_places_are_used() {
        let space = Arc::new(BodySpace::new(1, 100));
        let first = space.take(10).expect("first");
        assert_eq!(space.take(10).err().expect("busy").status(), 503);
        drop(first);
        assert!(space.take(10).is_ok());
    }

    #[test]
    fn bytes_are_refused_over_the_total() {
        let space = Arc::new(BodySpace::new(4, 100));
        let _first = space.take(60).expect("first");
        assert_eq!(space.take(41).err().expect("busy").status(), 503);
        assert!(space.take(40).is_ok());
    }

    #[test]
    fn a_dropped_ticket_gives_back_its_place_and_bytes() {
        let space = Arc::new(BodySpace::new(4, 100));
        let mut ticket = space.take(10).expect("ticket");
        ticket.grow(20).expect("grow");
        assert_eq!(space.in_use(), (1, 30));
        drop(ticket);
        assert_eq!(space.in_use(), (0, 0));
    }
}
