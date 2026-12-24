use crate::route_types::{ModelTable, NumberLimit};
use kyckr_handler::JobOutcome;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerResponse};
use yckr_core::shape::Shape;
use yckr_source::handler_declaration::lowercase_extension;
use yckr_source::project::DeclaredJob;

pub(in crate::server) struct JobInput {
    model: String,
    shape: Option<Shape>,
    limit: Option<NumberLimit>,
    models: ModelTable,
}

impl JobInput {
    const PLACE: &'static str = "body";
    const REFUSED: u16 = 400;

    pub(in crate::server) fn of(job: &DeclaredJob) -> Option<Arc<Self>> {
        let model = job.input()?;
        Some(Arc::new(Self {
            model: model.to_owned(),
            shape: job.input_shape().cloned(),
            limit: NumberLimit::of(&lowercase_extension(Path::new(job.relative())), model),
            models: job.input_models().clone(),
        }))
    }

    pub(in crate::server) fn model(&self) -> &str {
        &self.model
    }

    pub(in crate::server) fn refusal(&self, id: &str, value: &Value) -> Option<JobOutcome> {
        self.problem(value)
            .map(|problem| JobOutcome::Finished(Self::answer(id, &problem)))
    }

    fn problem(&self, value: &Value) -> Option<String> {
        let shape = self.shape.as_ref()?;
        self.models
            .check_limited(shape, self.limit, value, Self::PLACE)
            .err()
    }

    fn answer(id: &str, problem: &str) -> HandlerResponse {
        let error = format!("The job input does not fit: {problem}.");
        let body = HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: json!({ "error": error }).to_string(),
        };
        HandlerResponse::success(id, Self::REFUSED, HandlerHeaders::new(), body)
    }
}

#[cfg(test)]
mod tests {
    use super::JobInput;
    use crate::route_types::ModelTable;
    use serde_json::json;
    use yckr_core::shape::Shape;

    struct JobInputTests;

    impl JobInputTests {
        fn refuses_a_number(shape: Option<Shape>) -> bool {
            let input = JobInput {
                model: String::from("Mirror"),
                shape,
                limit: None,
                models: ModelTable::default(),
            };
            input.refusal("a1", &json!(3)).is_some()
        }
    }

    #[test]
    fn an_input_whose_shape_is_unknown_is_not_checked() {
        assert!(!JobInputTests::refuses_a_number(None));
        assert!(JobInputTests::refuses_a_number(Some(Shape::Text)));
    }
}
