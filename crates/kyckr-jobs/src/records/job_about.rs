#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobAbout {
    pub owner: Option<String>,
    pub title: Option<String>,
}

impl JobAbout {
    #[must_use]
    pub const fn new(owner: Option<String>, title: Option<String>) -> Self {
        Self { owner, title }
    }
}
