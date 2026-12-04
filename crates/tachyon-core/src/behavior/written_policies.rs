use super::{WrittenField, WrittenMarker, WrittenQuery};
use crate::Failure;
use crate::KyckrCode;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;
use yckr_core::behavior_input::Input;
use yckr_core::behavior_marker::Marker;
use yckr_core::sorted_json::SortedJson;

pub(crate) struct WrittenPolicies<'a> {
    input: Input<'a>,
    language: &'a str,
}

impl<'a> WrittenPolicies<'a> {
    pub(crate) fn new(path: &'a Path, source: &'a str, language: &'a str) -> Self {
        Self {
            input: Input {
                path,
                source,
                code: String::new(),
            },
            language,
        }
    }

    pub(crate) fn cache(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::cache_config(&self.input, &Self::marker(written))
    }

    pub(crate) fn method(
        &self,
        written: &WrittenMarker<'_>,
        parameter_count: usize,
    ) -> Result<(&'static str, Value), Failure> {
        self.chosen(written, parameter_count)
    }

    fn chosen(
        &self,
        written: &WrittenMarker<'_>,
        parameter_count: usize,
    ) -> Result<(&'static str, Value), Failure> {
        let marker = Self::marker(written);
        match written.name {
            "Cached" => Ok((
                "cacheable",
                super::cacheable(&self.input, &marker, parameter_count)?,
            )),
            "ClearCache" => Ok((
                "cacheEvict",
                super::mutations::policy(&self.input, &marker)?,
            )),
            "UpdateCache" => Ok(("cachePut", super::mutations::policy(&self.input, &marker)?)),
            _ => super::resilience_policy(&self.input, self.language, &marker),
        }
    }

    pub(crate) fn page(&self, written: &WrittenMarker<'_>, index: usize) -> Result<Value, Failure> {
        self.page_policy(written, index)
    }

    fn page_policy(&self, written: &WrittenMarker<'_>, index: usize) -> Result<Value, Failure> {
        let marker = Self::marker(written);
        match super::parameters::policy(&self.input, &marker, index, "")? {
            super::parameters::ParameterPolicy::Page(value) => Ok(value),
            _ => Err(self.input.failure(written.at, "PageDefaults takes one JSON object, for example [[PageDefaults({\"defaultSize\":20,\"maxSize\":100,\"sort\":[\"id\"]})]]")),
        }
    }

    pub(crate) fn store(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::queries::repository(&self.input, &Self::marker(written))
    }

    pub(crate) fn query(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::queries::explicit(&self.input, &Self::marker(written))
    }

    pub(crate) fn entity(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::entity(&self.input, &Self::marker(written))
    }

    pub(crate) fn table(&self, written: &WrittenMarker<'_>) -> Result<String, Failure> {
        super::single_string(&self.input, &Self::marker(written))
    }

    pub(crate) fn resolve_query(
        &self,
        store: &Value,
        entity: &Value,
        written: &WrittenQuery<'_>,
    ) -> Result<Value, Failure> {
        super::queries::resolve(
            &self.input,
            written.at,
            store,
            entity["name"].as_str().unwrap_or_default(),
            entity,
            entity["table"].as_str().unwrap_or_default(),
            written.method,
            written.arity,
            written.query,
            written.page,
        )
    }

    pub(crate) fn settings(
        &self,
        written: &WrittenMarker<'_>,
        fields: &[WrittenField<'_>],
        bounds: Map<String, Value>,
    ) -> Result<Value, Failure> {
        let marker = Self::marker(written);
        let mut policies = Map::new();
        policies.insert(
            String::from("configurationProperties"),
            super::configuration::properties(&self.input, &marker)?,
        );
        policies.insert(String::from("settingsBounds"), Value::Object(bounds));
        let fields: Vec<super::configuration::SettingsField> = fields
            .iter()
            .map(|field| super::configuration::SettingsField {
                name: field.name.to_owned(),
                type_source: field.type_source.to_owned(),
                initializer: field.initializer.map(str::to_owned),
                is_static: false,
            })
            .collect();
        super::configuration::derive(&self.input, written.at, &mut policies, &fields)?;
        Ok(policies
            .remove("configurationProperties")
            .unwrap_or(Value::Null))
    }

    pub(crate) fn setting(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::configuration::value(&self.input, &Self::marker(written))
    }

    pub(crate) fn condition(
        &self,
        written: &WrittenMarker<'_>,
        environment: &str,
    ) -> Result<Value, Failure> {
        let condition = super::configuration::conditional(&self.input, &Self::marker(written))?;
        let mut policies = Map::new();
        policies.insert(String::from("conditionalOnProperty"), condition.clone());
        super::configuration::validate(&self.input, written.at, &policies, true, environment)?;
        Ok(condition)
    }

    pub(crate) fn check_realm(
        &self,
        at: usize,
        policy: &str,
        value: Value,
        environment: &str,
    ) -> Result<(), Failure> {
        let policies = Map::from_iter([(policy.to_owned(), value)]);
        super::configuration::validate(&self.input, at, &policies, false, environment)
    }

    pub(crate) fn profiles(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::configuration::profiles(&self.input, &Self::marker(written))
    }

    pub(crate) fn test_settings(
        &self,
        written: &WrittenMarker<'_>,
        environment: &str,
    ) -> Result<Map<String, Value>, Failure> {
        let properties =
            super::testing::properties(&self.input, &Self::marker(written), environment)?;
        Ok(properties
            .as_object()
            .into_iter()
            .flat_map(SortedJson::entries)
            .filter_map(|(path, value)| {
                Self::property_text(value)
                    .map(|text| (path.replace('.', "_").to_ascii_uppercase(), text))
            })
            .collect())
    }

    fn property_text(value: &Value) -> Option<Value> {
        match value {
            Value::String(text) => Some(Value::String(text.clone())),
            Value::Null => None,
            other => Some(Value::String(SortedJson::text(other))),
        }
    }

    pub(crate) fn test_unit(&self, written: &WrittenMarker<'_>) -> Result<Value, Failure> {
        super::testing::unit(&self.input, &Self::marker(written))
    }

    pub(crate) fn resolve_mutations(
        &self,
        at: usize,
        methods: &mut BTreeMap<String, Map<String, Value>>,
    ) -> Result<(), Failure> {
        super::mutations::resolve(&self.input, at, methods)
    }

    pub(crate) fn failure(&self, at: usize, message: &str) -> Failure {
        self.input.failure(at, message.to_owned())
    }

    pub(crate) fn coded_failure(&self, code: u16, at: usize, message: &str) -> Failure {
        self.input
            .coded_failure(KyckrCode::of(code), at, message.to_owned())
    }

    fn marker(written: &WrittenMarker<'_>) -> Marker {
        Marker {
            name: written.name.to_owned(),
            arguments: written.arguments.to_owned(),
            span: written.at..written.at + 1,
            target: written.at,
            parameter: false,
        }
    }
}
