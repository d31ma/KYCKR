use crate::Failure;
use crate::KyckrCode;
use serde_json::Value;
use yckr_core::failure::diagnostic;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum EgressEnforcement {
    Proxy,
    #[default]
    Os,
}

impl EgressEnforcement {
    pub(crate) const PROPERTY: &'static str = "egress.enforcement";
    pub(crate) const FLOOR_FLAG: &'static str = "--egress-floor";
    const POINTER: &'static str = "/yon/egress/enforcement";
    const OS: &'static str = "os";
    const PROXY: &'static str = "proxy";

    pub(crate) fn from_document(document: &Value) -> Result<Self, Failure> {
        Self::parse(document.pointer(Self::POINTER))
    }

    pub(crate) fn parse(value: Option<&Value>) -> Result<Self, Failure> {
        value.map_or(Ok(Self::Os), Self::named)
    }

    pub fn floor_named(name: &str) -> Result<Self, Failure> {
        Self::from_name(name).ok_or_else(|| {
            Self::failure(format!(
                "{} must be '{}' or '{}', not '{name}'.",
                Self::FLOOR_FLAG,
                Self::OS,
                Self::PROXY
            ))
        })
    }

    pub(crate) fn check_floor(self, floor: Self) -> Result<(), Failure> {
        if self < floor {
            return Err(Self::failure(format!(
                "{} '{}' is weaker than the operator's {} '{}'.",
                Self::PROPERTY,
                self.name(),
                Self::FLOOR_FLAG,
                floor.name()
            )));
        }
        Ok(())
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Os => Self::OS,
            Self::Proxy => Self::PROXY,
        }
    }

    fn named(value: &Value) -> Result<Self, Failure> {
        value
            .as_str()
            .and_then(Self::from_name)
            .ok_or_else(Self::invalid)
    }

    fn from_name(name: &str) -> Option<Self> {
        [Self::Os, Self::Proxy]
            .into_iter()
            .find(|known| known.name() == name)
    }

    fn invalid() -> Failure {
        Self::failure(format!(
            "{} must be '{}' or '{}'.",
            Self::PROPERTY,
            Self::OS,
            Self::PROXY
        ))
    }

    fn failure(message: String) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2113),
            message,
            Some(String::from(
                "Leave egress.enforcement unset in server/application.json to let the operating system confine handler egress. 'proxy' also needs the operator's kyckr serve --egress-floor proxy (ADR 0113).",
            )),
            None,
        ))
    }
}
