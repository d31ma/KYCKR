use super::ResourceAccess;
use super::local_socket_refusal::LocalSocketRefusal;
use std::path::Path;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::UnixStream;

pub(super) struct LocalSocketExchange;

impl LocalSocketExchange {
    const LINE_END: u8 = b'\n';

    pub(super) async fn run(path: &Path, line: &str) -> Result<String, LocalSocketRefusal> {
        let mut stream = Self::connect(path).await?;
        Self::check_user(&stream)?;
        Self::send(&mut stream, line).await?;
        let received = Self::receive(stream).await?;
        Self::reply_line(received)
    }

    async fn connect(path: &Path) -> Result<UnixStream, LocalSocketRefusal> {
        UnixStream::connect(path)
            .await
            .map_err(|_| LocalSocketRefusal::Unanswered)
    }

    fn check_user(stream: &UnixStream) -> Result<(), LocalSocketRefusal> {
        let peer = stream.peer_cred().ok().map(|peer| peer.uid());
        Self::check_same_user(peer, rustix::process::geteuid().as_raw())
    }

    fn check_same_user(peer: Option<u32>, user: u32) -> Result<(), LocalSocketRefusal> {
        peer.filter(|peer| *peer == user)
            .map(|_| ())
            .ok_or(LocalSocketRefusal::Unanswered)
    }

    async fn send(stream: &mut UnixStream, line: &str) -> Result<(), LocalSocketRefusal> {
        let sent = [line.as_bytes(), &[Self::LINE_END]].concat();
        stream
            .write_all(&sent)
            .await
            .map_err(|_| LocalSocketRefusal::Unanswered)
    }

    async fn receive(stream: UnixStream) -> Result<Vec<u8>, LocalSocketRefusal> {
        let mut received = Vec::new();
        let mut limited = BufReader::new(stream.take(ResourceAccess::MAX_BYTES as u64));
        limited
            .read_until(Self::LINE_END, &mut received)
            .await
            .map_err(|_| LocalSocketRefusal::Unanswered)?;
        Ok(received)
    }

    fn reply_line(mut received: Vec<u8>) -> Result<String, LocalSocketRefusal> {
        let ended = received.pop_if(|last| *last == Self::LINE_END).is_some();
        if !ended {
            return Err(Self::unfinished(&received));
        }
        String::from_utf8(received).map_err(|_| LocalSocketRefusal::Unanswered)
    }

    fn unfinished(received: &[u8]) -> LocalSocketRefusal {
        if received.len() == ResourceAccess::MAX_BYTES {
            return LocalSocketRefusal::TooLong;
        }
        LocalSocketRefusal::Unanswered
    }
}

#[cfg(test)]
mod tests {
    use super::{LocalSocketExchange, LocalSocketRefusal};

    #[test]
    fn only_a_service_of_the_same_user_gets_the_line() {
        assert_eq!(LocalSocketExchange::check_same_user(Some(7), 7), Ok(()));
        for peer in [Some(8), Some(0), None] {
            assert_eq!(
                LocalSocketExchange::check_same_user(peer, 7),
                Err(LocalSocketRefusal::Unanswered)
            );
        }
    }
}
