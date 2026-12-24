use super::BodyUse;
use axum::body::Body;
use futures_util::stream::{self, Stream};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tokio::sync::{mpsc, oneshot};

pub struct StreamedBodies {
    pieces: mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
    claimed: oneshot::Sender<BodyUse>,
}

impl StreamedBodies {
    pub(super) const QUEUE: usize = 4;

    pub(super) fn park(
        request_id: String,
        pieces: mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
        claimed: oneshot::Sender<BodyUse>,
    ) {
        let parked = Self { pieces, claimed };
        let _stored = Self::waiting()
            .lock()
            .map(|mut waiting| waiting.insert(request_id, parked));
    }

    pub(super) fn forget(request_id: &str) {
        drop(Self::take(request_id));
    }

    #[must_use]
    pub fn claim(request_id: &str, body_use: BodyUse) -> Option<Body> {
        Self::take(request_id).map(|parked| parked.into_body(body_use))
    }

    #[must_use]
    pub fn waits(request_id: &str) -> bool {
        Self::waiting()
            .lock()
            .is_ok_and(|waiting| waiting.contains_key(request_id))
    }

    fn take(request_id: &str) -> Option<Self> {
        Self::waiting()
            .lock()
            .ok()
            .and_then(|mut waiting| waiting.remove(request_id))
    }

    fn into_body(self, body_use: BodyUse) -> Body {
        let _signalled = self.claimed.send(body_use);
        Body::from_stream(Self::chunks(self.pieces))
    }

    fn chunks(
        pieces: mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
    ) -> impl Stream<Item = Result<Vec<u8>, std::io::Error>> {
        stream::unfold(pieces, Self::next_chunk)
    }

    async fn next_chunk(
        mut pieces: mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
    ) -> Option<(
        Result<Vec<u8>, std::io::Error>,
        mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
    )> {
        let piece = pieces.recv().await?;
        Some((piece, pieces))
    }

    fn waiting() -> &'static Mutex<HashMap<String, Self>> {
        static WAITING: OnceLock<Mutex<HashMap<String, StreamedBodies>>> = OnceLock::new();
        WAITING.get_or_init(|| Mutex::new(HashMap::new()))
    }
}
