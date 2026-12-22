use kyckr_jobs::records::{JobAbout, JobFailure, JobViewer};
use serde_json::Value;
use yckr_core::failure::Failure;
use yckr_core::plan::Route;
use yckr_core::route_access::RouteAccess;

#[derive(Clone, Copy)]
pub(in crate::server) struct JobCaller<'a> {
    access: &'a RouteAccess,
    identity: Option<&'a Value>,
}

impl<'a> JobCaller<'a> {
    const NAMES: [&'static str; 2] = ["id", "user"];
    const ROLES: &'static str = "roles";

    pub(in crate::server) const fn new(route: &'a Route, identity: Option<&'a Value>) -> Self {
        Self {
            access: &route.access,
            identity,
        }
    }

    pub(in crate::server) fn viewer(&self, admin_role: Option<&str>) -> JobViewer {
        self.sees_all(admin_role)
            .then(JobViewer::everyone)
            .unwrap_or_else(|| JobViewer::owner(self.owner()))
    }

    pub(in crate::server) fn about(&self, title: Option<String>) -> Result<JobAbout, Failure> {
        let owner = self.owner();
        self.check_owner(owner.as_deref())?;
        Ok(JobAbout::new(owner, title))
    }

    fn check_owner(&self, owner: Option<&str>) -> Result<(), Failure> {
        match (self.access, owner) {
            (RouteAccess::SignedIn, None) => Err(JobFailure::no_owner()),
            _ => Ok(()),
        }
    }

    fn sees_all(&self, admin_role: Option<&str>) -> bool {
        match self.access {
            RouteAccess::Allow(_) => true,
            RouteAccess::SignedIn => admin_role.is_some_and(|role| self.has_role(role)),
            RouteAccess::Public | RouteAccess::Missing => false,
        }
    }

    fn has_role(&self, role: &str) -> bool {
        self.identity
            .and_then(|identity| identity.get(Self::ROLES))
            .and_then(Value::as_array)
            .is_some_and(|roles| roles.iter().any(|held| held.as_str() == Some(role)))
    }

    fn owner(&self) -> Option<String> {
        let identity = self.identity?;
        Self::NAMES
            .iter()
            .find_map(|name| Self::named(name, identity.get(name)?))
    }

    fn named(name: &str, value: &Value) -> Option<String> {
        let text = match value {
            Value::String(text) => text.trim().to_owned(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };
        Some(format!("{name}:{text}")).filter(|_| !text.is_empty())
    }
}
