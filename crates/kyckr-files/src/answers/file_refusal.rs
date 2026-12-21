#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRefusal {
    pub reason: String,
}

impl FileRefusal {
    pub const STATUS: u16 = 404;

    #[must_use]
    pub fn because(reason: &str) -> Self {
        Self {
            reason: String::from(reason),
        }
    }
}
