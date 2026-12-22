use super::LongCallFailure;
use crate::settings::NumberRule;
use serde_json::{Map, Value};
use std::time::Duration;
use yckr_core::failure::Failure;

pub struct LongCall {
    route: String,
    longest: Duration,
}

impl LongCall {
    const METHOD: &'static str = "method";
    const PATH: &'static str = "path";
    const MOST_SECONDS: &'static str = "mostseconds";
    const MEMBERS: [&'static str; 3] = [Self::METHOD, Self::PATH, Self::MOST_SECONDS];
    const RULE: NumberRule = NumberRule {
        pointer: "/mostseconds",
        property: "mostseconds",
        smallest: 1,
        largest: 24 * 60 * 60,
        default: 0,
        code: LongCallFailure::CODE,
    };

    pub fn from_value(value: &Value) -> Result<Self, Failure> {
        let members = value.as_object().ok_or_else(LongCallFailure::wrong_shape)?;
        Self::check_members(members)?;
        let method = Self::text(members, Self::METHOD)?;
        let path = Self::text(members, Self::PATH)?;
        let route = Self::route_name(method, path);
        let longest = Self::seconds(value, &route)?;
        Ok(Self { route, longest })
    }

    #[must_use]
    pub fn route_name(method: &str, path: &str) -> String {
        format!("{method} {path}")
    }

    #[must_use]
    pub fn route(&self) -> &str {
        &self.route
    }

    #[must_use]
    pub fn longest(&self) -> Duration {
        self.longest
    }

    fn check_members(members: &Map<String, Value>) -> Result<(), Failure> {
        let unknown = members
            .keys()
            .find(|name| !Self::MEMBERS.contains(&name.as_str()));
        unknown.map_or(Ok(()), |_| Err(LongCallFailure::wrong_shape()))
    }

    fn text<'a>(members: &'a Map<String, Value>, name: &str) -> Result<&'a str, Failure> {
        members
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(LongCallFailure::wrong_shape)
    }

    fn seconds(value: &Value, route: &str) -> Result<Duration, Failure> {
        value
            .pointer(Self::RULE.pointer)
            .and_then(Value::as_u64)
            .filter(|seconds| (Self::RULE.smallest..=Self::RULE.largest).contains(seconds))
            .map(Duration::from_secs)
            .ok_or_else(|| LongCallFailure::wrong_seconds(route, &Self::RULE))
    }
}
