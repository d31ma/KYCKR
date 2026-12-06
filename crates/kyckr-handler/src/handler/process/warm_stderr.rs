use super::warm_stderr_state::WarmStderrState;
use super::{Drained, HandlerCallLabel};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::JoinHandle;
use tokio::time::{Instant, timeout_at};

pub(super) struct WarmStderr {
    state: Arc<Mutex<WarmStderrState>>,
    task: JoinHandle<()>,
}

impl WarmStderr {
    const CHUNK_BYTES: usize = 8 * 1024;

    pub(super) fn spawn<R>(stderr: R, limit: usize) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
    {
        let state = Arc::new(Mutex::new(WarmStderrState::new()));
        let task = tokio::spawn(Self::read_all(stderr, Arc::clone(&state), limit));
        Self { state, task }
    }

    pub(super) fn take(&self) -> Drained {
        self.locked().take()
    }

    pub(super) fn take_after(&self, label: &HandlerCallLabel) -> Drained {
        self.locked().take_after(label)
    }

    pub(super) fn begin(&self) {
        let leftover = self.locked().begin();
        Self::report_late(leftover);
    }

    pub(super) async fn take_after_exit(mut self, deadline: Instant) -> Drained {
        let _finished = timeout_at(deadline, &mut self.task).await;
        self.task.abort();
        self.take()
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, WarmStderrState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn read_all<R>(mut stderr: R, state: Arc<Mutex<WarmStderrState>>, limit: usize)
    where
        R: AsyncRead + Unpin,
    {
        let mut chunk = vec![0_u8; Self::CHUNK_BYTES];
        let mut open = true;
        while open {
            open = Self::read_chunk(&mut stderr, &mut chunk, &state, limit).await;
        }
    }

    async fn read_chunk<R>(
        stderr: &mut R,
        chunk: &mut [u8],
        state: &Mutex<WarmStderrState>,
        limit: usize,
    ) -> bool
    where
        R: AsyncRead + Unpin,
    {
        let read = stderr.read(chunk).await.unwrap_or(0);
        let late = state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keep(&chunk[..read], limit);
        Self::report_late(late);
        read > 0
    }

    fn report_late(late: Option<(HandlerCallLabel, Drained)>) {
        if let Some((label, lines)) = late {
            lines.report_output(&label);
        }
    }
}
