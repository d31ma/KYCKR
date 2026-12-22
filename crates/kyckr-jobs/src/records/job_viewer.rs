use super::JobRecord;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobViewer {
    Everyone,
    Owner(String),
    Nobody,
}

impl JobViewer {
    #[must_use]
    pub const fn everyone() -> Self {
        Self::Everyone
    }

    #[must_use]
    pub fn owner(owner: Option<String>) -> Self {
        owner.map_or(Self::Nobody, Self::Owner)
    }

    #[must_use]
    pub fn sees(&self, record: &JobRecord) -> bool {
        self.sees_owner(record.owner.as_deref())
    }

    fn sees_owner(&self, owner: Option<&str>) -> bool {
        match self {
            Self::Everyone => true,
            Self::Owner(name) => owner == Some(name.as_str()),
            Self::Nobody => false,
        }
    }
}
