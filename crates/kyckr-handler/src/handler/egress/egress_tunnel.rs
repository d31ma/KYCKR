use super::{
    EgressHead, EgressPass, EgressPump, EgressRefusalReport, EgressRules, EgressTarget,
    TunnelOpening,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

pub(super) struct EgressTunnel;

impl EgressTunnel {
    const MAX_HEAD: usize = 16 * 1024;
    const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
    const ESTABLISHED: &'static [u8] = b"HTTP/1.1 200 Connection Established\r\n\r\n";
    const BAD_REQUEST: &'static str =
        "HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
    const BUSY: &'static [u8] =
        b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
    const UNREACHABLE: &'static str =
        "HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";

    pub(super) async fn serve(mut client: TcpStream, rules: Arc<EgressRules>) {
        let head = tokio::time::timeout(
            Self::HEAD_TIMEOUT,
            EgressHead::read(&mut client, Vec::new(), Self::MAX_HEAD),
        )
        .await;
        let target = Self::target(head.ok().flatten());
        let _ = Self::relay(client, target, &rules).await;
    }

    pub(super) async fn refuse_busy(mut client: TcpStream) {
        let _written = client.write_all(Self::BUSY).await;
    }

    fn target(head: Option<(String, Vec<u8>)>) -> Option<(EgressTarget, Vec<u8>)> {
        let (text, rest) = head?;
        Some((EgressTarget::read(&text)?, rest))
    }

    async fn relay(
        mut client: TcpStream,
        target: Option<(EgressTarget, Vec<u8>)>,
        rules: &EgressRules,
    ) -> std::io::Result<()> {
        match Self::decision(target.as_ref(), rules) {
            Ok((pass, rest)) => Self::connect(client, &pass, rest).await,
            Err(answer) => client.write_all(answer.as_bytes()).await,
        }
    }

    fn decision<'a>(
        target: Option<&'a (EgressTarget, Vec<u8>)>,
        rules: &'a EgressRules,
    ) -> Result<(EgressPass<'a>, &'a [u8]), String> {
        let (target, rest) = target.ok_or_else(|| String::from(Self::BAD_REQUEST))?;
        Ok((Self::allowed(EgressPass::of(target, rules))?, rest))
    }

    fn allowed(pass: EgressPass<'_>) -> Result<EgressPass<'_>, String> {
        if pass.allows() {
            return Ok(pass);
        }
        Err(Self::refusal(&pass))
    }

    async fn connect(client: TcpStream, pass: &EgressPass<'_>, rest: &[u8]) -> std::io::Result<()> {
        let upstream = Self::open(pass).await;
        Self::bridge(client, upstream, pass, rest).await
    }

    async fn open(pass: &EgressPass<'_>) -> Result<TcpStream, String> {
        let addresses = Self::addresses(pass).await?;
        let stream = TcpStream::connect(addresses.as_slice())
            .await
            .map_err(|_| String::from(Self::UNREACHABLE))?;
        pass.rules().note_connection(&pass.target().host, &stream);
        Ok(stream)
    }

    async fn addresses(pass: &EgressPass<'_>) -> Result<Vec<SocketAddr>, String> {
        let kept = pass
            .candidates()
            .await
            .map_err(|_| String::from(Self::UNREACHABLE))?;
        let kept = Self::some_of(kept).ok_or_else(|| Self::private_refusal(pass))?;
        Self::some_of(pass.fitting_the_form(kept)).ok_or_else(|| Self::clear_text_refusal(pass))
    }

    fn some_of(addresses: Vec<SocketAddr>) -> Option<Vec<SocketAddr>> {
        (!addresses.is_empty()).then_some(addresses)
    }

    async fn bridge(
        mut client: TcpStream,
        upstream: Result<TcpStream, String>,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> std::io::Result<()> {
        match upstream {
            Ok(mut upstream) => Self::pipe(&mut client, &mut upstream, pass, rest).await,
            Err(answer) => client.write_all(answer.as_bytes()).await,
        }
    }

    async fn pipe(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> std::io::Result<()> {
        let exchange = Self::greet_and_exchange(client, upstream, pass, rest);
        Self::until_removed(pass, exchange).await
    }

    async fn until_removed(
        pass: &EgressPass<'_>,
        exchange: impl Future<Output = std::io::Result<()>>,
    ) -> std::io::Result<()> {
        tokio::select! {
            biased;
            () = pass.removed() => Ok(()),
            exchanged = exchange => exchanged,
        }
    }

    async fn greet_and_exchange(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> std::io::Result<()> {
        let target = pass.target();
        client.write_all(Self::client_greeting(target)).await?;
        upstream.write_all(Self::upstream_head(target)).await?;
        Self::exchange(client, upstream, pass, rest).await
    }

    async fn exchange(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> std::io::Result<()> {
        if pass.target().tunnel {
            return Self::exchange_tunnel(client, upstream, pass, rest).await;
        }
        EgressPump::exchange_once(client, upstream, rest.to_vec(), pass.target().framing).await
    }

    async fn exchange_tunnel(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> std::io::Result<()> {
        let opening = Self::opening(client, upstream, pass, rest).await;
        Self::carry_or_refuse(client, upstream, opening).await
    }

    async fn opening(
        client: &mut TcpStream,
        upstream: &TcpStream,
        pass: &EgressPass<'_>,
        rest: &[u8],
    ) -> Result<Vec<u8>, String> {
        let peer = upstream.peer_addr();
        if peer.is_ok_and(|peer| pass.admits_clear_text(peer.ip())) {
            return Ok(rest.to_vec());
        }
        TunnelOpening::read_secure(client, rest)
            .await
            .ok_or_else(|| Self::clear_text_refusal(pass))
    }

    async fn carry_or_refuse(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        opening: Result<Vec<u8>, String>,
    ) -> std::io::Result<()> {
        match opening {
            Ok(opening) => Self::carry(client, upstream, &opening).await,
            Err(answer) => client.write_all(answer.as_bytes()).await,
        }
    }

    async fn carry(
        client: &mut TcpStream,
        upstream: &mut TcpStream,
        opening: &[u8],
    ) -> std::io::Result<()> {
        upstream.write_all(opening).await?;
        EgressPump::exchange(client, upstream).await
    }

    fn client_greeting(target: &EgressTarget) -> &'static [u8] {
        if target.tunnel {
            return Self::ESTABLISHED;
        }
        &[]
    }

    fn upstream_head(target: &EgressTarget) -> &[u8] {
        if target.tunnel {
            return &[];
        }
        &target.head
    }

    fn refusal(pass: &EgressPass<'_>) -> String {
        let (target, rules) = (pass.target(), pass.rules());
        rules
            .refusals()
            .note(&target.host, target.port, EgressRefusalReport::NOT_LISTED);
        let message = format!(
            "Tachyon refused a request to {}: {} does not list this host (ADR 0068).",
            target.host,
            rules.hosts().setting()
        );
        Self::forbidden(&message)
    }

    fn private_refusal(pass: &EgressPass<'_>) -> String {
        let (target, rules) = (pass.target(), pass.rules());
        rules.refusals().note(
            &target.host,
            target.port,
            EgressRefusalReport::PRIVATE_ADDRESS,
        );
        let message = format!(
            "Tachyon refused a request to {}: the name resolves only to loopback, private or link-local addresses that are not allowed for it. To reach a service on a private network by name, add the name and its network to yon.outgoing.private; to reach a loopback service, list a localhost name or its IP address in {} (ADR 0094). Addresses in 169.254.0.0/16 are always refused (ADR 0170).",
            target.host,
            rules.hosts().setting()
        );
        Self::forbidden(&message)
    }

    fn clear_text_refusal(pass: &EgressPass<'_>) -> String {
        let target = pass.target();
        pass.rules()
            .refusals()
            .note(&target.host, target.port, EgressRefusalReport::CLEAR_TEXT);
        let message = format!(
            "KYCKR refused a request to {}: only https may leave this machine's own networks. Plain http is allowed only to a local address of a localhost name, a listed IP address, a yon.outgoing.private name or a run-time entry with \"local\": true (ADR 0170).",
            target.host
        );
        Self::forbidden(&message)
    }

    fn forbidden(message: &str) -> String {
        format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",
            message.len()
        )
    }
}
