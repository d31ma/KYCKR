use super::{LongCall, LongCallFailure};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use yckr_core::failure::Failure;

#[derive(Default)]
pub struct LongCalls {
    limits: BTreeMap<String, Duration>,
}

impl LongCalls {
    const POINTER: &'static str = "/yon/handlers/bodyfile/longcalls";

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        document
            .pointer(Self::POINTER)
            .map_or_else(|| Ok(Self::default()), Self::read)
    }

    pub fn check_routes(&self, known: &[String]) -> Result<(), Failure> {
        self.limits
            .keys()
            .find(|route| !known.contains(route))
            .map_or(Ok(()), |route| {
                Err(LongCallFailure::no_such_route(route, known))
            })
    }

    #[must_use]
    pub fn longest(&self, method: &str, path: &str) -> Option<Duration> {
        self.limits
            .get(&LongCall::route_name(method, path))
            .copied()
    }

    fn read(value: &Value) -> Result<Self, Failure> {
        let entries = value.as_array().ok_or_else(LongCallFailure::wrong_shape)?;
        let mut calls = Self::default();
        for entry in entries {
            calls.add(&LongCall::from_value(entry)?)?;
        }
        Ok(calls)
    }

    fn add(&mut self, call: &LongCall) -> Result<(), Failure> {
        self.limits
            .insert(call.route().to_owned(), call.longest())
            .map_or(Ok(()), |_| Err(LongCallFailure::named_twice(call.route())))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::LongCalls;
    use serde_json::{Value, json};
    use std::time::Duration;

    fn read(calls: &Value) -> Result<LongCalls, String> {
        let document = json!({ "yon": { "handlers": { "bodyfile": { "longcalls": calls } } } });
        LongCalls::from_document(&document).map_err(|failure| failure.to_string())
    }

    fn with_seconds(seconds: &Value) -> Value {
        json!([{ "method": "PUT", "path": "/files/{name}", "mostseconds": seconds }])
    }

    fn refused(calls: &Value) -> String {
        let text = read(calls).err().expect("refused");
        assert!(text.contains("KY2210"), "{text}");
        assert!(text.contains("handlers.bodyfile.longcalls"), "{text}");
        text
    }

    #[test]
    fn without_the_property_no_route_has_a_longer_limit() {
        let calls = LongCalls::from_document(&json!({})).expect("no property");
        assert!(calls.longest("PUT", "/files/{name}").is_none());
        calls.check_routes(&[]).expect("nothing to check");
    }

    #[test]
    fn only_the_named_method_and_path_get_the_limit() {
        let calls = read(&with_seconds(&json!(7200))).expect("calls");
        assert_eq!(
            calls.longest("PUT", "/files/{name}"),
            Some(Duration::from_hours(2))
        );
        assert!(calls.longest("POST", "/files/{name}").is_none());
        assert!(calls.longest("PUT", "/files").is_none());
    }

    #[test]
    fn one_second_and_one_day_are_accepted() {
        read(&with_seconds(&json!(1))).expect("smallest");
        read(&with_seconds(&json!(86_400))).expect("largest");
    }

    #[test]
    fn seconds_outside_the_bound_are_refused() {
        for wrong in [json!(0), json!(86_401), json!(1.5), json!(-1), json!("60")] {
            let text = refused(&with_seconds(&wrong));
            assert!(text.contains("from 1 to 86400"), "{text}");
        }
    }

    #[test]
    fn a_wrong_shape_is_refused() {
        for wrong in [
            json!({}),
            json!(["PUT /files"]),
            json!([{ "path": "/files", "mostseconds": 60 }]),
            json!([{ "method": "PUT", "mostseconds": 60 }]),
            json!([{ "method": "PUT", "path": "/files", "mostseconds": 60, "more": 1 }]),
        ] {
            refused(&wrong);
        }
    }

    #[test]
    fn a_missing_limit_is_refused() {
        refused(&json!([{ "method": "PUT", "path": "/files" }]));
    }

    #[test]
    fn a_route_named_twice_is_refused() {
        let entry = json!({ "method": "PUT", "path": "/files", "mostseconds": 60 });
        let text = refused(&json!([entry.clone(), entry]));
        assert!(text.contains("more than once"), "{text}");
    }

    #[test]
    fn a_route_without_a_body_file_is_refused_with_the_known_routes() {
        let calls = read(&with_seconds(&json!(60))).expect("calls");
        let text = calls
            .check_routes(&[String::from("POST /files")])
            .expect_err("unknown route")
            .to_string();
        assert!(text.contains("PUT /files/{name}"), "{text}");
        assert!(text.contains("POST /files"), "{text}");
    }
}
