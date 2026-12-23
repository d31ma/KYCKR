use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};

pub(super) struct TunnelOpening;

impl TunnelOpening {
    const READ_CHUNK: usize = 16 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(10);
    const HELLO_LENGTH: usize = 6;
    const RECORD_START: &'static [u8] = &[0x16, 0x03];
    const HELLO_POSITION: usize = 5;
    const CLIENT_HELLO: u8 = 1;

    pub(super) async fn read_secure(
        client: &mut (impl AsyncRead + Unpin),
        early: &[u8],
    ) -> Option<Vec<u8>> {
        let opening = Self::read_in_time(client, early.to_vec()).await?;
        Self::is_empty_or_secure(&opening).then_some(opening)
    }

    async fn read_in_time(
        client: &mut (impl AsyncRead + Unpin),
        bytes: Vec<u8>,
    ) -> Option<Vec<u8>> {
        tokio::time::timeout(Self::TIMEOUT, Self::fill(client, bytes))
            .await
            .ok()?
            .ok()
    }

    async fn fill(
        client: &mut (impl AsyncRead + Unpin),
        mut bytes: Vec<u8>,
    ) -> std::io::Result<Vec<u8>> {
        let mut chunk = vec![0_u8; Self::READ_CHUNK];
        let mut open = true;
        while open && bytes.len() < Self::HELLO_LENGTH {
            let read = client.read(&mut chunk).await?;
            bytes.extend_from_slice(&chunk[..read]);
            open = read > 0;
        }
        Ok(bytes)
    }

    fn is_empty_or_secure(opening: &[u8]) -> bool {
        [opening.is_empty(), Self::is_client_hello(opening)].contains(&true)
    }

    fn is_client_hello(opening: &[u8]) -> bool {
        let kind = opening.get(Self::HELLO_POSITION);
        [
            opening.starts_with(Self::RECORD_START),
            kind == Some(&Self::CLIENT_HELLO),
        ] == [true, true]
    }
}
