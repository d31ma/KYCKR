use super::lingering_stream::LingeringStream;
use axum::serve::Listener;
use std::io::Result;
use std::net::SocketAddr;
use tokio::net::TcpListener;

pub(crate) struct LingeringListener {
    listener: TcpListener,
}

impl LingeringListener {
    pub(crate) const fn new(listener: TcpListener) -> Self {
        Self { listener }
    }
}

impl Listener for LingeringListener {
    type Io = LingeringStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, peer) = Listener::accept(&mut self.listener).await;
        (LingeringStream::new(stream), peer)
    }

    fn local_addr(&self) -> Result<Self::Addr> {
        self.listener.local_addr()
    }
}
