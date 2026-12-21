use std::fmt;
use std::io;

#[derive(Debug)]
pub struct BodyRefusal {
    status: u16,
    reason: &'static str,
    cause: Option<io::Error>,
}

impl BodyRefusal {
    pub const INCOMPLETE: u16 = 400;
    pub const TOO_SLOW: u16 = 408;
    pub const TOO_LARGE: u16 = 413;
    pub const FAILED: u16 = 500;
    pub const BUSY: u16 = 503;
    pub const DISK_FULL: u16 = 507;

    #[must_use]
    pub fn too_large() -> Self {
        Self::build(Self::TOO_LARGE, "the body is larger than allowed")
    }

    #[must_use]
    pub fn busy() -> Self {
        Self::build(Self::BUSY, "all body file places or bytes are in use")
    }

    #[must_use]
    pub fn disk_full() -> Self {
        Self::build(Self::DISK_FULL, "the disk for body files is nearly full")
    }

    #[must_use]
    pub fn too_slow() -> Self {
        Self::build(Self::TOO_SLOW, "the client sends the body too slowly")
    }

    #[must_use]
    pub fn incomplete() -> Self {
        Self::build(Self::INCOMPLETE, "the body ended before its length")
    }

    #[must_use]
    pub fn failed(cause: io::Error) -> Self {
        Self {
            status: Self::FAILED,
            reason: "the body file could not be written",
            cause: Some(cause),
        }
    }

    #[must_use]
    pub fn status(&self) -> u16 {
        self.status
    }

    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.reason
    }

    #[must_use]
    pub fn cause(&self) -> Option<&io::Error> {
        self.cause.as_ref()
    }

    fn build(status: u16, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            cause: None,
        }
    }
}

impl fmt::Display for BodyRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ({})", self.reason, self.status)
    }
}

impl std::error::Error for BodyRefusal {}

#[cfg(test)]
mod tests {
    use super::BodyRefusal;

    #[test]
    fn each_refusal_has_its_status() {
        assert_eq!(BodyRefusal::too_large().status(), 413);
        assert_eq!(BodyRefusal::busy().status(), 503);
        assert_eq!(BodyRefusal::disk_full().status(), 507);
        assert_eq!(BodyRefusal::too_slow().status(), 408);
        assert_eq!(BodyRefusal::incomplete().status(), 400);
        assert_eq!(
            BodyRefusal::failed(std::io::Error::other("x")).status(),
            500
        );
    }

    #[test]
    fn the_text_names_the_reason_and_status() {
        let text = BodyRefusal::busy().to_string();
        assert!(text.contains("in use") && text.contains("503"), "{text}");
    }
}
