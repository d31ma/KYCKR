use super::{
    BodyLength, BodyUse, HandlerCallLabel, ProcessFailure, StreamedBodies, WarmAnswer, WarmOutput,
    WarmProcess, body_frame::BodyFrame,
};
use crate::Failure;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use yckr_contracts::HandlerResponse;
use yckr_core::sorted_json::SortedJson;

pub(super) struct WarmBodyPump {
    process: WarmProcess,
    label: HandlerCallLabel,
    length: BodyLength,
    pieces: mpsc::Sender<Result<Vec<u8>, std::io::Error>>,
    claimed: oneshot::Receiver<BodyUse>,
}

impl WarmBodyPump {
    const CLAIM_LIMIT: Duration = Duration::from_secs(30);
    const IDLE_LIMIT: Duration = Duration::from_mins(1);
    const FAILED_EVENT: &'static str = "handler.body_failed";
    const FAILED: &'static str = "The handler body failed.";

    pub(super) fn start(
        head: HandlerResponse,
        process: WarmProcess,
        label: HandlerCallLabel,
    ) -> WarmAnswer<HandlerResponse> {
        let (sender, receiver) = mpsc::channel(StreamedBodies::QUEUE);
        let (claimed_sender, claimed) = oneshot::channel();
        StreamedBodies::park(head.request_id.clone(), receiver, claimed_sender);
        let pump = Self {
            process,
            label,
            length: BodyLength::of(&head.headers),
            pieces: sender,
            claimed,
        };
        drop(tokio::spawn(pump.run()));
        WarmAnswer::without_process(Ok(head))
    }

    async fn run(mut self) {
        let claimed = self.claim_in_time().await;
        let outcome = self.pump_when(claimed).await;
        self.finish(outcome).await;
    }

    async fn claim_in_time(&mut self) -> Option<BodyUse> {
        let claimed = timeout(Self::CLAIM_LIMIT, &mut self.claimed).await;
        StreamedBodies::forget(&self.label.request_id);
        claimed.ok().and_then(Result::ok)
    }

    async fn pump_when(&mut self, claimed: Option<BodyUse>) -> Result<bool, Failure> {
        let Some(body_use) = claimed else {
            return Ok(false);
        };
        self.length.apply(body_use);
        self.pump().await
    }

    async fn pump(&mut self) -> Result<bool, Failure> {
        let mut finished = None;
        while finished.is_none() {
            finished = self.step().await?;
        }
        Ok(finished.unwrap_or(true))
    }

    async fn step(&mut self) -> Result<Option<bool>, Failure> {
        let frame = self.next_frame().await?;
        let piece = BodyFrame::piece(&frame, &self.label.request_id)?;
        self.deliver(piece).await
    }

    async fn deliver(&mut self, piece: Option<Vec<u8>>) -> Result<Option<bool>, Failure> {
        match piece {
            None => self.complete().await,
            Some(bytes) => self.forward(bytes).await,
        }
    }

    async fn forward(&mut self, bytes: Vec<u8>) -> Result<Option<bool>, Failure> {
        let ready = self.length.accept(bytes)?;
        let delivered = self.send_ready(ready).await;
        Ok((!delivered).then_some(false))
    }

    async fn complete(&mut self) -> Result<Option<bool>, Failure> {
        let last = self.length.finish()?;
        Ok(Some(self.send_ready(last).await))
    }

    async fn send_ready(&self, ready: Option<Vec<u8>>) -> bool {
        match ready {
            None => true,
            Some(bytes) => self.pieces.send(Ok(bytes)).await.is_ok(),
        }
    }

    async fn next_frame(&mut self) -> Result<Vec<u8>, Failure> {
        let output = timeout(Self::IDLE_LIMIT, self.process.next_output())
            .await
            .map_err(|_| ProcessFailure::stream("The handler sent no body piece in time."))?;
        Self::frame_of(output)
    }

    fn frame_of(output: WarmOutput) -> Result<Vec<u8>, Failure> {
        match output {
            WarmOutput::Frame(payload) => Ok(payload),
            WarmOutput::Ended => Err(ProcessFailure::stream(
                "The handler stopped before its body was complete.",
            )),
            WarmOutput::Oversized => Err(ProcessFailure::stream(
                "A body frame exceeds the 16 MiB protocol limit.",
            )),
            WarmOutput::Truncated => Err(ProcessFailure::stream(
                "A body frame ended before its payload was complete.",
            )),
        }
    }

    async fn finish(self, outcome: Result<bool, Failure>) {
        let Self {
            process,
            pieces,
            label,
            ..
        } = self;
        let failure = outcome.err();
        Self::log(&label, failure.as_ref());
        Self::report(&pieces, failure.is_some()).await;
        drop(pieces);
        process.retire().await;
    }

    fn log(label: &HandlerCallLabel, failure: Option<&Failure>) {
        if let Some(failure) = failure {
            eprintln!("{}", SortedJson::text(&Self::failure_event(label, failure)));
        }
    }

    fn failure_event(label: &HandlerCallLabel, failure: &Failure) -> Value {
        let codes: Vec<String> = failure
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.to_string())
            .collect();
        let message = failure
            .diagnostics()
            .first()
            .map(|diagnostic| diagnostic.message.as_str());
        serde_json::json!({
            "event": Self::FAILED_EVENT,
            "request_id": label.request_id,
            "route": label.route,
            "handler": label.handler,
            "diagnostic_codes": codes,
            "message": message,
        })
    }

    async fn report(pieces: &mpsc::Sender<Result<Vec<u8>, std::io::Error>>, failed: bool) {
        if failed {
            let _sent = pieces.send(Err(std::io::Error::other(Self::FAILED))).await;
        }
    }
}
