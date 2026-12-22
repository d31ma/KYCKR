use super::BodyFileSettings;
use crate::settings::{NumberRule, SettingFailure};
use yckr_core::failure::Failure;

pub struct LongCallFailure;

impl LongCallFailure {
    pub const CODE: u16 = BodyFileSettings::CODE;
    const PROPERTY: &'static str = "handlers.bodyfile.longcalls";
    const NO_ROUTES: &'static str = "This project has no route with @FromBodyFile.";
    const ROUTE_SEPARATOR: &'static str = ", ";

    #[must_use]
    pub fn wrong_shape() -> Failure {
        Self::build(
            "must be a list of {\"method\", \"path\", \"mostseconds\"}, such as {\"method\": \"PUT\", \"path\": \"/files/{name}\", \"mostseconds\": 7200}.",
        )
    }

    #[must_use]
    pub fn wrong_seconds(route: &str, rule: &NumberRule) -> Failure {
        Self::build(&format!(
            "gives '{route}' a {} that is not a whole number from {} to {}.",
            rule.property, rule.smallest, rule.largest
        ))
    }

    #[must_use]
    pub fn named_twice(route: &str) -> Failure {
        Self::build(&format!("names '{route}' more than once."))
    }

    #[must_use]
    pub fn no_such_route(route: &str, known: &[String]) -> Failure {
        Self::build(&format!(
            "names '{route}', which is not a route with @FromBodyFile. {}",
            Self::known_routes(known)
        ))
    }

    fn known_routes(known: &[String]) -> String {
        if known.is_empty() {
            return String::from(Self::NO_ROUTES);
        }
        format!(
            "The routes with it are: {}.",
            known.join(Self::ROUTE_SEPARATOR)
        )
    }

    fn build(rule: &str) -> Failure {
        SettingFailure::build(Self::CODE, Self::PROPERTY, rule)
    }
}
