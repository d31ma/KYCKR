#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobAbout {
    pub owner: Option<String>,
    pub title: Option<String>,
}

impl JobAbout {
    const WORKER: &'static str = "worker:";
    const SERVER: &'static str = "server:start";

    #[must_use]
    pub const fn new(owner: Option<String>, title: Option<String>) -> Self {
        Self { owner, title }
    }

    #[must_use]
    pub fn by_worker(worker: &str, title: Option<String>) -> Self {
        Self::new(Some(format!("{}{worker}", Self::WORKER)), title)
    }

    #[must_use]
    pub fn by_server() -> Self {
        Self::new(Some(String::from(Self::SERVER)), None)
    }

    #[must_use]
    pub fn is_by_server(owner: Option<&str>) -> bool {
        owner == Some(Self::SERVER)
    }
}
