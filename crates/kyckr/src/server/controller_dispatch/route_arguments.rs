use super::whole_number_range::WholeNumberRange;
use super::{Rejection, RouteRequest};
use crate::route_types::{ModelTable, NumberLimit, TextValue};
use axum::http::HeaderMap;
use axum::http::header::COOKIE;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::shape::Shape;
use yckr_core::sorted_json::SortedJson;

pub(in crate::server) struct RouteArguments;

impl RouteArguments {
    pub(in crate::server) fn build(
        route: &Route,
        request: &RouteRequest<'_>,
        models: &ModelTable,
    ) -> Result<Vec<Value>, Rejection> {
        let query = Self::query_values(request.query);
        route
            .parameters
            .iter()
            .map(|parameter| Self::argument(parameter, request, &query, models))
            .collect()
    }

    fn argument(
        parameter: &RouteParameter,
        request: &RouteRequest<'_>,
        query: &BTreeMap<String, Vec<String>>,
        models: &ModelTable,
    ) -> Result<Value, Rejection> {
        match parameter.source {
            ParameterSource::Request => Ok(Value::Null),
            ParameterSource::Jobs => Ok(Self::jobs(request.jobs, &parameter.name)),
            ParameterSource::BodyFile => Ok(Self::body_file(request.body_file)),
            ParameterSource::Body => Self::body(parameter, request, models),
            ParameterSource::Query => Self::query(
                parameter,
                &query.get(&parameter.name).cloned().unwrap_or_default(),
                request.extension,
            ),
            ParameterSource::Path => {
                let text = request.parameters.get(&parameter.name).cloned();
                Self::text(parameter, text, request.extension)
            }
            ParameterSource::Header => {
                let text = Self::header(request.headers, &parameter.name);
                Self::text(parameter, text, request.extension)
            }
            ParameterSource::Cookie => {
                let text = Self::cookie(request.headers, &parameter.name);
                Self::text(parameter, text, request.extension)
            }
            ParameterSource::Identity => Self::identity(request.identity, &parameter.shape, models),
        }
    }

    fn place(source: ParameterSource) -> &'static str {
        match source {
            ParameterSource::Path => "path",
            ParameterSource::Query => "query",
            ParameterSource::Header => "header",
            ParameterSource::Cookie => "cookie",
            ParameterSource::Identity => "identity",
            ParameterSource::Jobs => "jobs",
            ParameterSource::Body | ParameterSource::BodyFile | ParameterSource::Request => "body",
        }
    }

    fn jobs(lists: &BTreeMap<String, Value>, job: &str) -> Value {
        lists
            .get(job)
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()))
    }

    fn text(
        parameter: &RouteParameter,
        text: Option<String>,
        extension: &str,
    ) -> Result<Value, Rejection> {
        let place = Self::place(parameter.source);
        text.map_or_else(
            || Self::missing_text(parameter, place),
            |text| Self::converted_text(parameter, place, &text, extension),
        )
    }

    fn missing_text(parameter: &RouteParameter, place: &'static str) -> Result<Value, Rejection> {
        if parameter.shape.is_optional() {
            return Ok(Value::Null);
        }
        let message = format!("The {place} value '{}' is required.", parameter.name);
        Err(Rejection::new(place, &parameter.name, &message))
    }

    fn converted_text(
        parameter: &RouteParameter,
        place: &'static str,
        text: &str,
        extension: &str,
    ) -> Result<Value, Rejection> {
        let range = Self::range(parameter, &parameter.shape, extension);
        Self::converted(&parameter.shape, range, text).map_err(|expected| {
            let message = format!("The {place} value '{}' must be {expected}.", parameter.name);
            Rejection::new(place, &parameter.name, &message)
        })
    }

    fn range(
        parameter: &RouteParameter,
        shape: &Shape,
        extension: &str,
    ) -> Option<WholeNumberRange> {
        matches!(shape.inner(), Shape::Integer)
            .then(|| WholeNumberRange::of(extension, &parameter.type_text))
            .flatten()
    }

    fn converted(
        shape: &Shape,
        range: Option<WholeNumberRange>,
        text: &str,
    ) -> Result<Value, String> {
        range.map_or_else(
            || TextValue::convert(shape, text).ok_or_else(|| TextValue::plain_name(shape)),
            |range| range.read(text),
        )
    }

    fn query(
        parameter: &RouteParameter,
        values: &[String],
        extension: &str,
    ) -> Result<Value, Rejection> {
        Self::list_item(&parameter.shape).map_or_else(
            || Self::text(parameter, values.first().cloned(), extension),
            |item| Self::query_list(parameter, item, values, extension),
        )
    }

    fn list_item(shape: &Shape) -> Option<&Shape> {
        Self::direct_list_item(Self::without_optional(shape))
    }

    fn without_optional(shape: &Shape) -> &Shape {
        match shape {
            Shape::Optional(inner) => inner,
            other => other,
        }
    }

    fn direct_list_item(shape: &Shape) -> Option<&Shape> {
        match shape {
            Shape::List(item) => Some(item),
            _ => None,
        }
    }

    fn query_list(
        parameter: &RouteParameter,
        item: &Shape,
        values: &[String],
        extension: &str,
    ) -> Result<Value, Rejection> {
        let range = Self::range(parameter, item, extension);
        values
            .iter()
            .map(|value| Self::query_item(parameter, item, range, value))
            .collect::<Result<Vec<Value>, Rejection>>()
            .map(Value::Array)
    }

    fn query_item(
        parameter: &RouteParameter,
        item: &Shape,
        range: Option<WholeNumberRange>,
        value: &str,
    ) -> Result<Value, Rejection> {
        Self::converted(item, range, value).map_err(|expected| {
            let message = format!("Each query value '{}' must be {expected}.", parameter.name);
            Rejection::new("query", &parameter.name, &message)
        })
    }

    fn query_values(query: Option<&str>) -> BTreeMap<String, Vec<String>> {
        let mut values: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let pairs = query
            .map(|query| url::form_urlencoded::parse(query.as_bytes()))
            .into_iter()
            .flatten();
        for (name, value) in pairs {
            values
                .entry(name.into_owned())
                .or_default()
                .push(value.into_owned());
        }
        values
    }

    fn header(headers: &HeaderMap, name: &str) -> Option<String> {
        let value = headers.get(name.to_ascii_lowercase().as_str())?;
        std::str::from_utf8(value.as_bytes())
            .ok()
            .map(str::to_owned)
    }

    fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
        headers
            .get_all(COOKIE)
            .iter()
            .filter_map(|header| header.to_str().ok())
            .flat_map(|text| text.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    }

    fn body(
        parameter: &RouteParameter,
        request: &RouteRequest<'_>,
        models: &ModelTable,
    ) -> Result<Value, Rejection> {
        let shape = &parameter.shape;
        let value = Self::parsed_body(request.body)?;
        Self::check_body_present(&value, shape)?;
        let limit = NumberLimit::of(request.extension, &parameter.type_text);
        models
            .check_limited(shape, limit, &value, "body")
            .map_err(|message| {
                Rejection::new(
                    "body",
                    "",
                    &format!("The request body does not fit: {message}."),
                )
            })?;
        Ok(value)
    }

    fn body_file(path: Option<&Path>) -> Value {
        path.map_or(Value::Null, |path| {
            Value::String(path.to_string_lossy().into_owned())
        })
    }

    fn identity(
        identity: Option<&Value>,
        shape: &Shape,
        models: &ModelTable,
    ) -> Result<Value, Rejection> {
        let value = identity.cloned().unwrap_or_default();
        models
            .check(shape, &value, "identity")
            .map_err(|_| Rejection::identity_mismatch())?;
        Ok(value)
    }

    fn parsed_body(body: &[u8]) -> Result<Value, Rejection> {
        if body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(body)
            .map(SortedJson::into_sorted)
            .map_err(|_| Rejection::new("body", "", "The request body is not valid JSON."))
    }

    fn check_body_present(value: &Value, shape: &Shape) -> Result<(), Rejection> {
        if value.is_null() && !shape.is_optional() && *shape != Shape::Any {
            return Err(Rejection::new("body", "", "The request body is required."));
        }
        Ok(())
    }
}
