use super::{
    EgressProxy, EgressResolver, EgressRules, HostTrial, RuntimeHostEntry, RuntimeHostGroup,
    RuntimeHosts,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use yckr_core::safety::DeclaredHosts;

const LOOPBACK: &str = "127.0.0.1";
const GROUP: &str = "partners";
const REQUEST: &str = "request-1";
const MOST: usize = 2;
const NAME: &str = "files.partner.example";
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

struct Trials {
    folder: tempfile::TempDir,
    runtime: Arc<RuntimeHosts>,
    guard: SocketAddr,
}

impl Trials {
    async fn start(ports: &[u16], local: bool) -> Self {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("partners.json");
        let group = RuntimeHostGroup::new(GROUP, ports, MOST, &[], file).expect("group");
        let group = if local {
            group.with_local_entries()
        } else {
            group
        };
        let runtime = Arc::new(RuntimeHosts::open(group).expect("runtime hosts"));
        let declared = DeclaredHosts::listed(&["api.example.com"], "outgoing.hosts");
        let resolver = EgressResolver::fixed(&[IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        let rules = EgressRules::new(declared, resolver).with_runtime(Arc::clone(&runtime));
        let guard = EgressProxy::start_with(rules).await.expect("guard");
        Self {
            folder,
            runtime,
            guard,
        }
    }

    fn begin(&self) -> HostTrial {
        HostTrial::begin(&self.runtime, GROUP, &self.guard.to_string(), REQUEST).expect("trial")
    }

    fn command(host: &str, port: u16, local: bool) -> Value {
        json!({ "group": GROUP, "host": host, "port": port, "local": local })
    }

    fn accepted(trial: &HostTrial, host: &str, port: u16, local: bool) -> String {
        let answer = trial.answer(&Self::command(host, port, local));
        let proxy = answer["proxy"].as_str().expect("a guard address");
        let (credential, _) = proxy
            .trim_start_matches("http://")
            .split_once('@')
            .expect("a credential");
        format!(
            "Proxy-Authorization: Basic {}\r\n",
            STANDARD.encode(credential)
        )
    }

    fn assert_refused(trial: &HostTrial, command: &Value) {
        let answer = trial.answer(command);
        assert!(answer["refused"].is_string(), "{command}: {answer}");
        assert!(answer["proxy"].is_null(), "{command}: {answer}");
    }

    async fn get(&self, host: &str, port: u16, credential: &str) -> String {
        let request =
            format!("GET http://{host}:{port}/ HTTP/1.1\r\nHost: {host}\r\n{credential}\r\n");
        let mut stream = TcpStream::connect(self.guard).await.expect("guard");
        stream.write_all(request.as_bytes()).await.expect("request");
        Self::all(&mut stream).await
    }

    async fn all(stream: &mut TcpStream) -> String {
        let mut answer = Vec::new();
        tokio::time::timeout(ANSWER_LIMIT, stream.read_to_end(&mut answer))
            .await
            .expect("the guard closes the connection")
            .expect("answer");
        String::from_utf8_lossy(&answer).into_owned()
    }

    async fn recording_service() -> (u16, Arc<Mutex<String>>) {
        let listener = TcpListener::bind((LOOPBACK, 0)).await.expect("service");
        let port = listener.local_addr().expect("address").port();
        let seen = Arc::new(Mutex::new(String::new()));
        let recorded = Arc::clone(&seen);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let mut request = vec![0_u8; 2048];
                let read = stream.read(&mut request).await.expect("read");
                recorded
                    .lock()
                    .expect("record")
                    .push_str(&String::from_utf8_lossy(&request[..read]));
                let answer =
                    "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached";
                stream.write_all(answer.as_bytes()).await.expect("write");
            }
        });
        (port, seen)
    }
}

#[tokio::test]
async fn a_tried_host_is_reached_only_with_the_credential_of_its_own_request() {
    let (port, seen) = Trials::recording_service().await;
    let trials = Trials::start(&[port], true).await;
    let trial = trials.begin();
    let other = trials.begin();
    let credential = Trials::accepted(&trial, LOOPBACK, port, true);
    let reached = trials.get(LOOPBACK, port, &credential).await;
    assert!(reached.ends_with("reached"), "{reached}");
    let other_credential = Trials::accepted(&other, NAME, port, false);
    for foreign in [
        "",
        "Proxy-Authorization: Basic dHJpYWw6eA==\r\n",
        &other_credential,
    ] {
        let refused = trials.get(LOOPBACK, port, foreign).await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{foreign}: {refused}");
    }
    let twice = format!("{credential}{credential}");
    let refused = trials.get(LOOPBACK, port, &twice).await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    let seen = seen.lock().expect("record").to_ascii_lowercase();
    assert!(!seen.contains("proxy-authorization"), "{seen}");
}

#[tokio::test]
async fn a_tried_host_is_refused_after_the_request_ends() {
    let (port, _) = Trials::recording_service().await;
    let trials = Trials::start(&[port], true).await;
    let trial = trials.begin();
    let credential = Trials::accepted(&trial, LOOPBACK, port, true);
    drop(trial);
    let refused = trials.get(LOOPBACK, port, &credential).await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    let later = trials.begin();
    let later_credential = Trials::accepted(&later, LOOPBACK, port, true);
    let replayed = trials.get(LOOPBACK, port, &credential).await;
    assert!(replayed.starts_with("HTTP/1.1 403"), "{replayed}");
    let reached = trials.get(LOOPBACK, port, &later_credential).await;
    assert!(reached.ends_with("reached"), "{reached}");
}

#[tokio::test]
async fn an_open_trial_connection_closes_when_the_request_ends() {
    let listener = TcpListener::bind((LOOPBACK, 0)).await.expect("service");
    let port = listener.local_addr().expect("address").port();
    let trials = Trials::start(&[port], true).await;
    let trial = trials.begin();
    let credential = Trials::accepted(&trial, LOOPBACK, port, true);
    let mut stream = TcpStream::connect(trials.guard).await.expect("guard");
    let request = format!("CONNECT {LOOPBACK}:{port} HTTP/1.1\r\n{credential}\r\n");
    stream.write_all(request.as_bytes()).await.expect("request");
    let (_held, _) = listener.accept().await.expect("accept");
    let mut greeting = [0_u8; 12];
    stream.read_exact(&mut greeting).await.expect("greeting");
    assert_eq!(&greeting, b"HTTP/1.1 200");
    drop(trial);
    Trials::all(&mut stream).await;
}

#[tokio::test]
async fn a_trial_keeps_every_rule_of_the_final_list() {
    let strict = Trials::start(&[443], false).await;
    let trial = strict.begin();
    for host in [
        "localhost",
        "*.example.com",
        "192.168.1.1",
        "169.254.169.254",
        "2130706433",
    ] {
        Trials::assert_refused(&trial, &Trials::command(host, 443, false));
    }
    for command in [
        Trials::command(LOOPBACK, 443, true),
        Trials::command(NAME, 80, false),
        json!({ "group": "others", "host": NAME, "port": 443, "local": false }),
        json!({ "host": NAME, "port": 443, "local": false }),
        json!({ "group": GROUP, "host": NAME, "port": 65536, "local": false }),
    ] {
        Trials::assert_refused(&trial, &command);
    }
    let local = Trials::start(&[443], true).await;
    let trial = local.begin();
    Trials::assert_refused(&trial, &Trials::command("169.254.169.254", 443, true));
    Trials::assert_refused(&trial, &Trials::command(LOOPBACK, 443, false));
}

#[tokio::test]
async fn a_method_marked_for_another_group_tries_nothing() {
    let trials = Trials::start(&[443], false).await;
    let guard = trials.guard.to_string();
    let trial = HostTrial::begin(&trials.runtime, "others", &guard, REQUEST).expect("trial");
    Trials::assert_refused(&trial, &Trials::command(NAME, 443, false));
    let named = json!({ "group": "others", "host": NAME, "port": 443, "local": false });
    Trials::assert_refused(&trial, &named);
}

#[tokio::test]
async fn one_request_tries_at_most_as_many_hosts_as_the_group_holds() {
    let trials = Trials::start(&[443], false).await;
    let trial = trials.begin();
    Trials::accepted(&trial, "a.partner.example", 443, false);
    Trials::accepted(&trial, "b.partner.example", 443, false);
    Trials::assert_refused(&trial, &Trials::command("c.partner.example", 443, false));
    Trials::accepted(&trial, "B.partner.example.", 443, false);
}

#[tokio::test]
async fn a_tried_name_that_answers_loopback_is_refused_unless_it_is_marked_local() {
    let (port, _) = Trials::recording_service().await;
    let trials = Trials::start(&[port], true).await;
    let trial = trials.begin();
    let credential = Trials::accepted(&trial, NAME, port, false);
    let refused = trials.get(NAME, port, &credential).await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    Trials::accepted(&trial, NAME, port, true);
    let reached = trials.get(NAME, port, &credential).await;
    assert!(reached.ends_with("reached"), "{reached}");
}

#[tokio::test]
async fn a_trial_changes_neither_the_list_nor_its_file() {
    let trials = Trials::start(&[443], false).await;
    let kept = RuntimeHostEntry::new("kept.partner.example", 443);
    trials.runtime.replace("admin", &[kept]).expect("list");
    let file = trials.folder.path().join("partners.json");
    let before = std::fs::read(&file).expect("file");
    let trial = trials.begin();
    Trials::accepted(&trial, NAME, 443, false);
    assert!(!trials.runtime.allows(NAME, 443));
    assert!(trials.runtime.allows("kept.partner.example", 443));
    drop(trial);
    assert_eq!(std::fs::read(&file).expect("file"), before);
}
