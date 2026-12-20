use std::future::Future;
use std::io::{IoSlice, Result};
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::Sleep;

pub(crate) struct LingeringStream {
    stream: TcpStream,
    limit: Option<Pin<Box<Sleep>>>,
}

impl LingeringStream {
    const LONGEST_WAIT: Duration = Duration::from_secs(2);
    const DISCARDED_AT_ONCE: usize = 8_192;

    pub(crate) const fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            limit: None,
        }
    }

    fn poll_answer_ended(&mut self, context: &mut Context<'_>) -> Poll<Result<()>> {
        if self.limit.is_some() {
            return Poll::Ready(Ok(()));
        }
        ready!(Pin::new(&mut self.stream).poll_shutdown(context))?;
        self.limit = Some(Box::pin(tokio::time::sleep(Self::LONGEST_WAIT)));
        Poll::Ready(Ok(()))
    }

    fn poll_limit(&mut self, context: &mut Context<'_>) -> Poll<()> {
        self.limit
            .as_mut()
            .map_or(Poll::Ready(()), |limit| limit.as_mut().poll(context))
    }

    fn poll_peer_ended(&mut self, context: &mut Context<'_>) -> Poll<()> {
        while ready!(self.poll_discarded(context)) {}
        Poll::Ready(())
    }

    fn poll_discarded(&mut self, context: &mut Context<'_>) -> Poll<bool> {
        let mut bytes = [0_u8; Self::DISCARDED_AT_ONCE];
        let mut buffer = ReadBuf::new(&mut bytes);
        let read = ready!(Pin::new(&mut self.stream).poll_read(context, &mut buffer));
        Poll::Ready([read.is_ok(), buffer.filled().is_empty()] == [true, false])
    }

    fn first_ready(waits: [Poll<()>; 2]) -> Poll<Result<()>> {
        if waits == [Poll::Pending, Poll::Pending] {
            return Poll::Pending;
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncRead for LingeringStream {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_read(context, buffer)
    }
}

impl AsyncWrite for LingeringStream {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<Result<usize>> {
        Pin::new(&mut self.get_mut().stream).poll_write(context, bytes)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        slices: &[IoSlice<'_>],
    ) -> Poll<Result<usize>> {
        Pin::new(&mut self.get_mut().stream).poll_write_vectored(context, slices)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        let this = self.get_mut();
        ready!(this.poll_answer_ended(context))?;
        Self::first_ready([this.poll_limit(context), this.poll_peer_ended(context)])
    }
}
