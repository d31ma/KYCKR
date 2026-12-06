use crate::Failure;
use crate::check_rejection::CheckProblem;
use crate::handler::frame::{FrameLimits, HandlerFrame};
use crate::handler::topic_bus::TopicOutbox;
use futures_util::future::OptionFuture;
use serde_json::Value;
use std::sync::Arc;
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerProtocolError, HandlerResponse,
    HandlerResponseKind, HandlerViolation,
};
use yckr_core::sorted_json::SortedJson;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DirectResponse {
    status: u16,
    #[serde(default)]
    headers: HandlerHeaders,
    #[serde(default)]
    body: Option<DirectBody>,
    #[serde(default)]
    topics: Vec<Value>,
    #[serde(default)]
    violations: Vec<HandlerViolation>,
    #[serde(default)]
    unhandled: bool,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum DirectBody {
    Text(String),
    Encoded(HandlerBody),
}

impl DirectBody {
    fn into_body(self) -> HandlerBody {
        match self {
            Self::Text(data) => HandlerBody {
                encoding: HandlerBodyEncoding::Utf8,
                data,
            },
            Self::Encoded(body) => body,
        }
    }
}

impl DirectResponse {
    const PUBLICATION_STOPPED: &'static str = "Topic publication stopped before it finished.";
    const NO_TOPICS: &'static str = "This handler has no topic models.";
    const UNHANDLED_CODE: &'static str = "KY2201";
    const UNHANDLED_MESSAGE: &'static str = "Handler execution failed.";

    pub(super) async fn parse(
        bytes: &[u8],
        request_id: &str,
        outbox: Option<Arc<TopicOutbox>>,
    ) -> Result<HandlerResponse, Failure> {
        let mut parsed = Self::read(bytes)?;
        let topics = std::mem::take(&mut parsed.topics);
        let publishing = (!topics.is_empty()).then(|| Self::publish(topics, outbox, request_id));
        OptionFuture::from(publishing).await;
        Ok(parsed.into_response(request_id))
    }

    fn read(bytes: &[u8]) -> Result<Self, Failure> {
        Self::check_size(bytes)?;
        let text = std::str::from_utf8(bytes).map_err(|_| {
            HandlerFrame::protocol_failure(2004, "Direct handler output is not valid UTF-8.")
        })?;
        let trimmed = text.trim();
        let parsed: Self = serde_json::from_str(trimmed).map_err(|error| {
            let preview: String = trimmed.chars().take(200).collect();
            HandlerFrame::protocol_failure(
                2004,
                &format!(
                    "Direct handler must write one JSON object with a status: {error}. \
                     Wrote: {preview}"
                ),
            )
        })?;
        parsed.check_status()?;
        parsed.check_violations()?;
        Ok(parsed)
    }

    async fn publish(topics: Vec<Value>, outbox: Option<Arc<TopicOutbox>>, request_id: &str) {
        let published =
            tokio::task::spawn_blocking(move || Self::publish_all(&topics, outbox.as_deref()));
        let failures = published
            .await
            .unwrap_or_else(|_| vec![Self::PUBLICATION_STOPPED]);
        for message in failures {
            Self::print_topic_failure(request_id, message);
        }
    }

    fn publish_all(topics: &[Value], outbox: Option<&TopicOutbox>) -> Vec<&'static str> {
        topics
            .iter()
            .filter_map(|command| Self::publish_one(command, outbox).err())
            .collect()
    }

    fn publish_one(command: &Value, outbox: Option<&TopicOutbox>) -> Result<(), &'static str> {
        outbox.ok_or(Self::NO_TOPICS)?.publish(command)
    }

    fn print_topic_failure(request_id: &str, message: &str) {
        eprintln!(
            "{}",
            SortedJson::text(&serde_json::json!({
                "event": "handler.topic_failed",
                "request_id": request_id,
                "message": message,
            }))
        );
    }

    fn check_size(bytes: &[u8]) -> Result<(), Failure> {
        if bytes.len() > FrameLimits::MAX_BYTES {
            return Err(HandlerFrame::protocol_failure(
                2004,
                "Direct handler wrote more than the frame limit.",
            ));
        }
        Ok(())
    }

    fn check_status(&self) -> Result<(), Failure> {
        if !(100..=599).contains(&self.status) {
            return Err(HandlerFrame::protocol_failure(
                2004,
                "Direct handler status must be a valid HTTP status.",
            ));
        }
        Ok(())
    }

    fn check_violations(&self) -> Result<(), Failure> {
        if self.violations.is_empty() || CheckProblem::accepts(&self.violations) {
            return Ok(());
        }
        Err(HandlerFrame::protocol_failure(
            2004,
            "Direct handler violations must name a field path and a Checked rule.",
        ))
    }

    fn into_response(self, request_id: &str) -> HandlerResponse {
        if !self.violations.is_empty() {
            return Self::rejection(self.violations, request_id);
        }
        let error = Self::unhandled_error(self.unhandled);
        HandlerResponse {
            protocol_version: HandlerResponse::PROTOCOL_VERSION,
            kind: HandlerResponseKind::Response,
            request_id: String::from(request_id),
            status: self.status,
            headers: self.headers,
            body: self.body.map(DirectBody::into_body),
            error,
        }
    }

    fn unhandled_error(unhandled: bool) -> Option<HandlerProtocolError> {
        unhandled.then(|| HandlerProtocolError::new(Self::UNHANDLED_CODE, Self::UNHANDLED_MESSAGE))
    }

    fn rejection(violations: Vec<HandlerViolation>, request_id: &str) -> HandlerResponse {
        HandlerResponse::error(
            request_id,
            CheckProblem::STATUS,
            HandlerProtocolError::check_rejected(violations),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DirectResponse;

    #[tokio::test]
    async fn a_direct_rejection_becomes_a_check_rejected_response() -> Result<(), String> {
        let written = br#"{"status":422,"violations":[{"field":"name","rule":"NotEmpty"}]}"#;
        let response = DirectResponse::parse(written, "req", None)
            .await
            .map_err(|failure| format!("{failure:?}"))?;
        assert_eq!(response.status, 422);
        assert!(response.body.is_none());
        let error = response.error.ok_or("no error")?;
        assert!(error.is_check_rejection());
        assert_eq!(error.violations.len(), 1);
        assert_eq!(error.violations[0].field, "name");
        Ok(())
    }

    #[tokio::test]
    async fn an_unhandled_direct_answer_keeps_its_body_and_carries_the_mark() -> Result<(), String>
    {
        let written =
            br#"{"status":500,"unhandled":true,"body":"{\"error\":\"Handler failed.\"}"}"#;
        let response = DirectResponse::parse(written, "req", None)
            .await
            .map_err(|failure| format!("{failure:?}"))?;
        assert_eq!(response.status, 500);
        assert_eq!(
            response.body.ok_or("no body")?.data,
            r#"{"error":"Handler failed."}"#
        );
        assert_eq!(response.error.ok_or("no mark")?.code, "KY2201");
        Ok(())
    }

    #[tokio::test]
    async fn malformed_direct_violations_fail_the_handler() {
        let bodies: [&[u8]; 3] = [
            br#"{"status":422,"violations":[{"field":"a b","rule":"NotEmpty"}]}"#,
            br#"{"status":422,"violations":[{"field":"name","rule":"notBlank"}]}"#,
            br#"{"status":422,"violations":[{"field":"name"}]}"#,
        ];
        for body in bodies {
            assert!(DirectResponse::parse(body, "req", None).await.is_err());
        }
    }
}
