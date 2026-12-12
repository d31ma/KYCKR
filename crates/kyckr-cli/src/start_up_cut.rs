use crate::stop_watch::StopWatch;
use kyckr::{CompilerGroups, DevServer, Failure};
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::time::Instant;

pub struct StartUpCut;

impl StartUpCut {
    const LIMIT: Duration = Duration::from_secs(10);
    const STOPPED_CODE: u16 = 2116;

    pub async fn race<F>(bind: F, watch: &StopWatch) -> Result<Option<DevServer>, Failure>
    where
        F: Future<Output = Result<DevServer, Failure>>,
    {
        let mut bind = std::pin::pin!(bind);
        let ender = tokio::spawn(Self::end_after_stop(watch.seen()));
        let first = tokio::select! {
            biased;
            () = watch.seen() => None,
            result = bind.as_mut() => Some(result),
        };
        let started = Self::after_first(first, watch.has_stopped(), bind).await;
        ender.abort();
        started
    }

    async fn end_after_stop(seen: impl Future<Output = ()>) {
        seen.await;
        tokio::time::sleep(Self::LIMIT).await;
        CompilerGroups::end_all();
    }

    async fn after_first<F>(
        first: Option<Result<DevServer, Failure>>,
        stopped: bool,
        bind: Pin<&mut F>,
    ) -> Result<Option<DevServer>, Failure>
    where
        F: Future<Output = Result<DevServer, Failure>>,
    {
        match first {
            None => Self::cut(bind).await,
            Some(_) if stopped => Ok(Self::ended()),
            Some(Err(failure)) if Self::probe_stopped(&failure) => Ok(Self::ended()),
            Some(result) => result.map(Some),
        }
    }

    async fn cut<F>(bind: Pin<&mut F>) -> Result<Option<DevServer>, Failure>
    where
        F: Future<Output = Result<DevServer, Failure>>,
    {
        let _finished = tokio::time::timeout_at(Instant::now() + Self::LIMIT, bind).await;
        Ok(Self::ended())
    }

    fn ended() -> Option<DevServer> {
        CompilerGroups::end_all();
        None
    }

    fn probe_stopped(failure: &Failure) -> bool {
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code.number() == Self::STOPPED_CODE)
    }
}
