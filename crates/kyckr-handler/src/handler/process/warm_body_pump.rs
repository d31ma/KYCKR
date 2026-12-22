use super::{
    ProcessFailure, StreamedBodies, WarmAnswer, WarmOutput, WarmProcess, body_frame::BodyFrame,
};
use crate::Failure;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use yckr_contracts::HandlerResponse;

pub(super) struct WarmBodyPump {
    process: WarmProcess,
    request_id: String,
    pieces: mpsc::Sender<Result<Vec<u8>, std::io::Error>>,
    claimed: oneshot::Receiver<()>,
}

impl WarmBodyPump {
    const CLAIM_LIMIT: Duration = Duration::from_secs(30);
    const IDLE_LIMIT: Duration = Duration::from_secs(60);
    const FAILED: &'static str = "The handler body failed.";

    pub(super) fn start(
        head: HandlerResponse,
        process: WarmProcess,
    ) -> WarmAnswer<HandlerResponse> {
        let (sender, receiver) = mpsc::channel(StreamedBodies::QUEUE);
        let (claimed_sender, claimed) = oneshot::channel();
        StreamedBodies::park(head.request_id.clone(), receiver, claimed_sender);
        let pump = Self {
            process,
            request_id: head.request_id.clone(),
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

    async fn claim_in_time(&mut self) -> bool {
        let claimed = timeout(Self::CLAIM_LIMIT, &mut self.claimed).await;
        StreamedBodies::forget(&self.request_id);
        claimed.is_ok_and(|signal| signal.is_ok())
    }

    async fn pump_when(&mut self, claimed: bool) -> Result<bool, Failure> {
        if !claimed {
            return Ok(false);
        }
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
        let piece = BodyFrame::piece(&frame, &self.request_id)?;
        Ok(self.deliver(piece).await)
    }

    async fn deliver(&self, piece: Option<Vec<u8>>) -> Option<bool> {
        match piece {
            None => Some(true),
            Some(bytes) => self.send(bytes).await,
        }
    }

    async fn send(&self, bytes: Vec<u8>) -> Option<bool> {
        let sent = self.pieces.send(Ok(bytes)).await;
        sent.err().map(|_| false)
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
            process, pieces, ..
        } = self;
        Self::report(&pieces, outcome.is_err()).await;
        drop(pieces);
        process.retire().await;
    }

    async fn report(pieces: &mpsc::Sender<Result<Vec<u8>, std::io::Error>>, failed: bool) {
        if failed {
            let _sent = pieces.send(Err(std::io::Error::other(Self::FAILED))).await;
        }
    }
}
