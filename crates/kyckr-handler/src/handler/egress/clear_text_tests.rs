use super::{
    EgressProxy, EgressResolver, EgressRules, HostTrial, RuntimeHostEntry, RuntimeHostGroup,
    RuntimeHosts,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use yckr_core::safety::{DeclaredHosts, PrivateHosts};

const LISTED: &str = "api.example.com";
const ADDED: &str = "files.partner.example";
const PUBLIC: &str = "93.184.216.34";
const LOOPBACK: &str = "127.0.0.1";
const LINK_LOCAL: [&str; 4] = [
    "169.254.0.1",
    "169.254.10.20",
    "169.254.255.255",
    "::ffff:169.254.10.20",
];
const GROUP: &str = "partners";
const HTTPS_RULE: &str = "only https";
const SERVICE_ANSWER: &str =
    "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached";
const CLIENT_HELLO: [u8; 12] = [0x16, 3, 1, 0, 7, 1, 0, 0, 3, 3, 3, 9];
const ANSWER_LIMIT: Duration = Duration::from_secs(15);

struct RecordingService {
    port: u16,
    seen: Arc<Mutex<Vec<u8>>>,
}

impl RecordingService {
    async fn start(address: IpAddr) -> Self {
        let listener = TcpListener::bind((address, 0)).await.expect("service");
        let port = listener.local_addr().expect("service address").port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&seen);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let request = Self::request(&mut stream).await;
                recorded.lock().expect("record").extend(request);
                let _written = stream.write_all(SERVICE_ANSWER.as_bytes()).await;
            }
        });
        Self { port, seen }
    }

    async fn request(stream: &mut TcpStream) -> Vec<u8> {
        let mut request = Vec::new();
        let mut chunk = vec![0_u8; 2048];
        let mut open = true;
        while open && request.len() < CLIENT_HELLO.len() {
            let read = stream.read(&mut chunk).await.expect("read");
            request.extend_from_slice(&chunk[..read]);
            open = read > 0;
        }
        request
    }

    fn seen(&self) -> Vec<u8> {
        self.seen.lock().expect("record").clone()
    }
}

struct Guarded {
    _folder: tempfile::TempDir,
    runtime: Arc<RuntimeHosts>,
    guard: SocketAddr,
}

impl Guarded {
    async fn start(listed: &str, port: u16, networks: &[&str], answer: IpAddr) -> Self {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("partners.json");
        let group = RuntimeHostGroup::new(GROUP, &[port], 4, networks, file)
            .expect("group")
            .with_local_entries();
        let runtime = Arc::new(RuntimeHosts::open(group).expect("runtime hosts"));
        let declared = DeclaredHosts::listed(&[listed], "outgoing.hosts");
        let rules = EgressRules::new(declared, EgressResolver::fixed(&[answer]))
            .with_runtime(Arc::clone(&runtime));
        let guard = EgressProxy::start_with(rules).await.expect("guard");
        Self {
            _folder: folder,
            runtime,
            guard,
        }
    }

    fn add(&self, entry: RuntimeHostEntry) {
        self.runtime.replace("admin", &[entry]).expect("added");
    }

    async fn send(&self, parts: &[&[u8]]) -> String {
        send_to(self.guard, parts).await
    }
}

async fn send_to(guard: SocketAddr, parts: &[&[u8]]) -> String {
    let mut stream = TcpStream::connect(guard).await.expect("guard");
    for part in parts {
        stream.write_all(part).await.expect("request");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut answer = Vec::new();
    tokio::time::timeout(ANSWER_LIMIT, stream.read_to_end(&mut answer))
        .await
        .expect("the guard answers and closes the connection")
        .expect("answer");
    String::from_utf8_lossy(&answer).into_owned()
}

fn address(text: &str) -> IpAddr {
    text.parse().expect("address")
}

fn plain(host: &str, port: u16) -> String {
    format!("GET http://{host}:{port}/ HTTP/1.1\r\nHost: {host}\r\n\r\n")
}

fn tunnel(host: &str, port: u16) -> String {
    format!("CONNECT {host}:{port} HTTP/1.1\r\n\r\n")
}

fn own_private_address() -> IpAddr {
    let socket = UdpSocket::bind("0.0.0.0:0").expect("socket");
    socket
        .connect("10.255.255.254:9")
        .expect("this machine has a route to a private network");
    socket.local_addr().expect("local address").ip()
}

fn assert_https_rule(answer: &str) {
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(answer.contains(HTTPS_RULE), "{answer}");
}

#[tokio::test]
async fn clear_text_to_a_listed_public_host_is_refused() {
    let guarded = Guarded::start(LISTED, 443, &[], address(PUBLIC)).await;

    let answer = guarded.send(&[plain(LISTED, 80).as_bytes()]).await;

    assert_https_rule(&answer);
}

#[tokio::test]
async fn clear_text_to_a_listed_public_address_is_refused() {
    let guarded = Guarded::start(PUBLIC, 443, &[], address(PUBLIC)).await;

    let answer = guarded.send(&[plain(PUBLIC, 80).as_bytes()]).await;

    assert_https_rule(&answer);
}

#[tokio::test]
async fn clear_text_to_a_private_name_that_answers_a_public_address_is_refused() {
    let entries = json!([{ "host": ADDED, "networks": ["10.0.0.0/8"] }]);
    let private = PrivateHosts::parse(Some(&entries), &[ADDED.to_owned()]).expect("private");
    let declared = DeclaredHosts::listed(&[ADDED], "outgoing.hosts").with_private(private);
    let rules = EgressRules::new(declared, EgressResolver::fixed(&[address(PUBLIC)]));
    let guard = EgressProxy::start_with(rules).await.expect("guard");

    let answer = send_to(guard, &[plain(ADDED, 80).as_bytes()]).await;

    assert_https_rule(&answer);
}

#[tokio::test]
async fn clear_text_to_a_marked_name_that_answers_a_public_address_is_refused() {
    let guarded = Guarded::start(LISTED, 80, &[], address(PUBLIC)).await;
    guarded.add(RuntimeHostEntry::local(ADDED, 80));

    let answer = guarded.send(&[plain(ADDED, 80).as_bytes()]).await;

    assert_https_rule(&answer);
}

#[tokio::test]
async fn clear_text_to_an_unmarked_entry_is_refused_in_both_request_forms() {
    let private = own_private_address();
    let service = RecordingService::start(private).await;
    let network = private.to_string();
    let guarded = Guarded::start(LISTED, service.port, &[&network], private).await;
    guarded.add(RuntimeHostEntry::new(ADDED, service.port));

    let direct = guarded.send(&[plain(ADDED, service.port).as_bytes()]).await;
    let tunnelled = guarded
        .send(&[
            tunnel(ADDED, service.port).as_bytes(),
            b"GET / HTTP/1.1\r\n\r\n",
        ])
        .await;
    let early = format!("{}GET / HTTP/1.1\r\n\r\n", tunnel(ADDED, service.port));
    let early = guarded.send(&[early.as_bytes()]).await;

    assert_https_rule(&direct);
    for answer in [tunnelled, early] {
        let (greeting, inside) = answer.split_once("\r\n\r\n").expect("greeting");
        assert!(greeting.starts_with("HTTP/1.1 200"), "{answer}");
        assert_https_rule(inside);
    }
    assert!(service.seen().is_empty(), "{:?}", service.seen());
}

#[tokio::test]
async fn a_secure_tunnel_to_an_unmarked_entry_is_carried_without_a_change() {
    let private = own_private_address();
    let service = RecordingService::start(private).await;
    let network = private.to_string();
    let guarded = Guarded::start(LISTED, service.port, &[&network], private).await;
    guarded.add(RuntimeHostEntry::new(ADDED, service.port));
    let connect = tunnel(ADDED, service.port);

    let whole = guarded.send(&[connect.as_bytes(), &CLIENT_HELLO]).await;
    let (first, second) = CLIENT_HELLO.split_at(3);
    let split = guarded.send(&[connect.as_bytes(), first, second]).await;

    assert!(whole.ends_with("reached"), "{whole}");
    assert!(split.ends_with("reached"), "{split}");
    assert_eq!(service.seen(), [CLIENT_HELLO, CLIENT_HELLO].concat());
}

#[tokio::test]
async fn a_marked_entry_takes_clear_text_in_both_request_forms() {
    let service = RecordingService::start(address(LOOPBACK)).await;
    let guarded = Guarded::start(LISTED, service.port, &[], address(LOOPBACK)).await;
    guarded.add(RuntimeHostEntry::local(ADDED, service.port));

    let direct = guarded.send(&[plain(ADDED, service.port).as_bytes()]).await;
    let tunnelled = guarded
        .send(&[
            tunnel(ADDED, service.port).as_bytes(),
            b"GET / HTTP/1.1\r\n\r\n",
        ])
        .await;

    assert!(direct.ends_with("reached"), "{direct}");
    assert!(tunnelled.ends_with("reached"), "{tunnelled}");
}

#[tokio::test]
async fn clear_text_to_a_tried_host_needs_the_mark() {
    let guarded = Guarded::start(LISTED, 80, &[], address(PUBLIC)).await;
    let trial = HostTrial::begin(
        &guarded.runtime,
        GROUP,
        &guarded.guard.to_string(),
        "request-1",
    )
    .expect("trial");
    let answer =
        trial.answer(&json!({ "group": GROUP, "host": ADDED, "port": 80, "local": false }));
    let proxy = answer["proxy"].as_str().expect("guard address");
    let (credential, _) = proxy
        .trim_start_matches("http://")
        .split_once('@')
        .expect("credential");
    let request = format!(
        "GET http://{ADDED}/ HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n",
        STANDARD.encode(credential)
    );

    assert_https_rule(&guarded.send(&[request.as_bytes()]).await);
}

#[tokio::test]
async fn a_listed_link_local_address_is_refused_in_both_request_forms() {
    for host in LINK_LOCAL {
        let guarded = Guarded::start(host, 443, &[], address(host)).await;
        let target = match address(host) {
            IpAddr::V4(_) => host.to_owned(),
            IpAddr::V6(_) => format!("[{host}]"),
        };

        let direct = guarded.send(&[plain(&target, 80).as_bytes()]).await;
        let tunnelled = guarded.send(&[tunnel(&target, 443).as_bytes()]).await;

        assert!(direct.starts_with("HTTP/1.1 403"), "{host}: {direct}");
        assert!(tunnelled.starts_with("HTTP/1.1 403"), "{host}: {tunnelled}");
    }
}

#[tokio::test]
async fn a_marked_name_that_answers_a_link_local_address_is_refused() {
    for answer in LINK_LOCAL {
        let guarded = Guarded::start(LISTED, 443, &[], address(answer)).await;
        guarded.add(RuntimeHostEntry::local(ADDED, 443));

        let reply = guarded.send(&[tunnel(ADDED, 443).as_bytes()]).await;

        assert!(reply.starts_with("HTTP/1.1 403"), "{answer}: {reply}");
    }
}

#[tokio::test]
async fn a_marked_link_local_address_cannot_be_added() {
    let guarded = Guarded::start(LISTED, 443, &[], address(PUBLIC)).await;
    for host in LINK_LOCAL {
        let refused = guarded
            .runtime
            .replace("admin", &[RuntimeHostEntry::local(host, 443)]);

        assert!(refused.is_err(), "{host}");
        assert!(!guarded.runtime.allows(host, 443), "{host}");
    }
}
