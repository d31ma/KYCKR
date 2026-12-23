use super::{
    EgressProxy, EgressResolver, EgressRules, RuntimeHostEntry, RuntimeHostGroup, RuntimeHosts,
};
use std::net::{IpAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use yckr_core::safety::DeclaredHosts;

const ADDED_HOST: &str = "api.partner.example";
const LISTED_HOST: &str = "api.example.com";
const CALLER: &str = "user-7";
const CLIENT_HELLO: &str = "\u{16}\u{3}\u{1}\u{0}\u{1}\u{1}";

fn address(text: &str) -> IpAddr {
    text.parse().expect("address")
}

fn list_file(folder: &tempfile::TempDir) -> PathBuf {
    folder.path().join("outgoing").join("partners.json")
}

fn group(file: &Path, ports: &[u16], networks: &[&str]) -> RuntimeHostGroup {
    RuntimeHostGroup::new("partners", ports, 4, networks, file.to_path_buf()).expect("group")
}

fn opened(file: &Path, ports: &[u16], networks: &[&str]) -> RuntimeHosts {
    RuntimeHosts::open(group(file, ports, networks)).expect("runtime hosts")
}

fn entry(host: &str, port: u16) -> RuntimeHostEntry {
    RuntimeHostEntry::new(host, port)
}

fn marked(host: &str, port: u16) -> RuntimeHostEntry {
    RuntimeHostEntry::local(host, port)
}

fn local_group(file: &Path, ports: &[u16]) -> RuntimeHosts {
    RuntimeHosts::open(group(file, ports, &[]).with_local_entries()).expect("runtime hosts")
}

fn rules(runtime: &Arc<RuntimeHosts>, answers: &[IpAddr]) -> EgressRules {
    let declared = DeclaredHosts::listed(&[LISTED_HOST], "outgoing.hosts");
    EgressRules::new(declared, EgressResolver::fixed(answers)).with_runtime(Arc::clone(runtime))
}

async fn send(guard: std::net::SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(guard).await.expect("guard connection");
    stream.write_all(request.as_bytes()).await.expect("request");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.expect("answer");
    String::from_utf8_lossy(&answer).into_owned()
}

fn get(host: &str, port: u16) -> String {
    format!("GET http://{host}:{port}/ HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n")
}

fn secure(host: &str, port: u16) -> String {
    format!("CONNECT {host}:{port} HTTP/1.1\r\n\r\n{CLIENT_HELLO}")
}

async fn answer_through(rules: EgressRules, host: &str, port: u16) -> String {
    let guard = EgressProxy::start_with(rules).await.expect("guard");
    send(guard, &get(host, port)).await
}

fn own_private_address() -> IpAddr {
    let socket = UdpSocket::bind("0.0.0.0:0").expect("socket");
    socket
        .connect("10.255.255.254:9")
        .expect("this machine has a route to a private network");
    socket.local_addr().expect("local address").ip()
}

async fn answering_service(address: IpAddr) -> u16 {
    let listener = TcpListener::bind((address, 0)).await.expect("service");
    let port = listener.local_addr().expect("service address").port();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let mut request = vec![0_u8; 1024];
            let _read = stream.read(&mut request).await.expect("read");
            let answer = "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached";
            stream.write_all(answer.as_bytes()).await.expect("write");
        }
    });
    port
}

async fn silent_service(address: IpAddr) -> u16 {
    let listener = TcpListener::bind((address, 0)).await.expect("service");
    let port = listener.local_addr().expect("service address").port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        tokio::time::sleep(Duration::from_mins(1)).await;
        drop(stream);
    });
    port
}

fn network_of(private: IpAddr) -> String {
    format!("{private}/32")
}

fn refused_code(failure: &yckr_core::failure::Failure, code: &str) -> bool {
    failure.to_string().contains(code)
}

#[tokio::test]
async fn runtime_hosts_are_off_without_a_group() {
    let runtime = Arc::new(RuntimeHosts::off());
    let answer = answer_through(
        rules(&runtime, &[address("93.184.216.34")]),
        ADDED_HOST,
        443,
    )
    .await;

    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(runtime.replace(CALLER, &[entry(ADDED_HOST, 443)]).is_err());
    assert!(!runtime.allows(ADDED_HOST, 443));
}

#[test]
fn runtime_hosts_refuse_every_never_address_as_a_listed_address() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = opened(
        &list_file(&folder),
        &[443],
        &["10.0.0.0/8", "fc00::/7", "100.64.0.0/10"],
    );
    let never = [
        "127.0.0.1",
        "::1",
        "169.254.169.254",
        "169.254.1.1",
        "fe80::1",
        "100.100.100.200",
        "fd00:ec2::254",
        "0.0.0.0",
        "::",
        "::ffff:127.0.0.1",
        "localhost",
        "app.localhost",
    ];
    for host in never {
        let refused = runtime.replace(CALLER, &[entry(host, 443)]);
        assert!(
            refused
                .as_ref()
                .is_err_and(|failure| refused_code(failure, "KY2221")),
            "{host}"
        );
        assert!(!runtime.allows(host, 443), "{host}");
    }
}

#[tokio::test]
async fn runtime_hosts_refuse_every_never_address_reached_through_dns() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(opened(
        &list_file(&folder),
        &[443],
        &["10.0.0.0/8", "fc00::/7", "100.64.0.0/10"],
    ));
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");
    let never = [
        "127.0.0.1",
        "::1",
        "169.254.169.254",
        "fe80::1",
        "100.100.100.200",
        "fd00:ec2::254",
        "::ffff:127.0.0.1",
        "0.0.0.0",
    ];
    for answer in never {
        let reply = answer_through(rules(&runtime, &[address(answer)]), ADDED_HOST, 443).await;
        assert!(reply.starts_with("HTTP/1.1 403"), "{answer}: {reply}");
    }
}

#[tokio::test]
async fn runtime_hosts_refuse_a_private_address_when_the_group_names_no_network() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(opened(&list_file(&folder), &[443], &[]));
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");

    let reply = answer_through(rules(&runtime, &[address("10.1.2.3")]), ADDED_HOST, 443).await;

    assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
    assert!(runtime.replace(CALLER, &[entry("10.1.2.3", 443)]).is_err());
}

#[tokio::test]
async fn runtime_hosts_refuse_a_private_address_outside_the_named_networks() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(opened(&list_file(&folder), &[443], &["192.168.77.0/24"]));
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");

    let reply = answer_through(rules(&runtime, &[address("10.1.2.3")]), ADDED_HOST, 443).await;

    assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");
    assert!(runtime.replace(CALLER, &[entry("10.1.2.3", 443)]).is_err());
}

#[tokio::test]
async fn runtime_hosts_accept_a_private_address_inside_a_named_network() {
    let private = own_private_address();
    let port = answering_service(private).await;
    let folder = tempfile::tempdir().expect("folder");
    let network = network_of(private);
    let runtime = Arc::new(opened(&list_file(&folder), &[port], &[network.as_str()]));
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, port)])
        .expect("added");

    let guard = EgressProxy::start_with(rules(&runtime, &[private]))
        .await
        .expect("guard");
    let reply = send(guard, &secure(ADDED_HOST, port)).await;

    assert!(reply.ends_with("reached"), "{reply}");
}

#[test]
fn runtime_hosts_refuse_a_wildcard_a_wrong_port_and_too_many_hosts_and_keep_the_list() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = opened(&list_file(&folder), &[443, 8443], &[]);
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");
    let too_many = [
        entry("a.partner.example", 443),
        entry("b.partner.example", 443),
        entry("c.partner.example", 443),
        entry("d.partner.example", 443),
        entry("e.partner.example", 443),
    ];
    let refused: [&[RuntimeHostEntry]; 5] = [
        &[entry("*.partner.example", 443)],
        &[entry("partner.example", 80)],
        &too_many,
        &[entry("bad_name.example", 443)],
        &[
            entry("a.partner.example", 443),
            entry("a.partner.example", 443),
        ],
    ];
    for list in refused {
        let failure = runtime.replace(CALLER, list).expect_err("refused");
        assert!(refused_code(&failure, "KY2221"), "{failure}");
        assert!(runtime.allows(ADDED_HOST, 443));
        assert!(!runtime.allows("partner.example", 80));
    }
}

#[test]
fn runtime_hosts_compare_the_host_and_port_exactly() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = opened(&list_file(&folder), &[443, 8443], &[]);
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");

    assert!(runtime.allows(ADDED_HOST, 443));
    assert!(!runtime.allows(ADDED_HOST, 8443));
    assert!(!runtime.allows("x.api.partner.example", 443));
    assert!(!runtime.allows("partner.example", 443));
    assert!(!runtime.allows("api.partner.example.evil", 443));
}

#[tokio::test]
async fn runtime_hosts_open_a_new_host_without_a_restart() {
    let private = own_private_address();
    let port = answering_service(private).await;
    let folder = tempfile::tempdir().expect("folder");
    let network = network_of(private);
    let runtime = Arc::new(opened(&list_file(&folder), &[port], &[network.as_str()]));
    let guard = EgressProxy::start_with(rules(&runtime, &[private]))
        .await
        .expect("guard");

    let before = send(guard, &secure(ADDED_HOST, port)).await;
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, port)])
        .expect("added");
    let after = send(guard, &secure(ADDED_HOST, port)).await;

    assert!(before.starts_with("HTTP/1.1 403"), "{before}");
    assert!(after.ends_with("reached"), "{after}");
}

#[tokio::test]
async fn runtime_hosts_close_the_open_connection_of_a_removed_host() {
    let private = own_private_address();
    let port = silent_service(private).await;
    let folder = tempfile::tempdir().expect("folder");
    let network = network_of(private);
    let runtime = Arc::new(opened(&list_file(&folder), &[port], &[network.as_str()]));
    runtime
        .replace(CALLER, &[entry(ADDED_HOST, port)])
        .expect("added");
    let guard = EgressProxy::start_with(rules(&runtime, &[private]))
        .await
        .expect("guard");
    let mut stream = TcpStream::connect(guard).await.expect("guard connection");
    let connect =
        format!("CONNECT {ADDED_HOST}:{port} HTTP/1.1\r\nHost: {ADDED_HOST}:{port}\r\n\r\n");
    stream.write_all(connect.as_bytes()).await.expect("connect");
    let mut greeting = vec![0_u8; 39];
    stream.read_exact(&mut greeting).await.expect("greeting");

    runtime.replace(CALLER, &[]).expect("removed");
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut rest)).await;

    assert!(String::from_utf8_lossy(&greeting).starts_with("HTTP/1.1 200"));
    assert!(closed.is_ok(), "the connection stayed open");
}

#[test]
fn runtime_hosts_keep_the_list_across_a_restart() {
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    opened(&file, &[443], &[])
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");

    let reopened = opened(&file, &[443], &[]);

    assert!(reopened.allows(ADDED_HOST, 443));
}

#[cfg(unix)]
#[test]
fn runtime_hosts_write_the_file_for_the_server_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    opened(&file, &[443], &[])
        .replace(CALLER, &[entry(ADDED_HOST, 443)])
        .expect("added");

    let mode = std::fs::metadata(&file)
        .expect("metadata")
        .permissions()
        .mode();

    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn runtime_hosts_refuse_to_start_from_a_damaged_file() {
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("folder");
    let damaged = [
        "not json",
        "[[\"127.0.0.1\", 443]]",
        "[[\"api.partner.example\", 80]]",
        "[[\"*.partner.example\", 443]]",
        "{\"hosts\": []}",
        "[[\"a.example\",443],[\"b.example\",443],[\"c.example\",443],[\"d.example\",443],[\"e.example\",443]]",
    ];
    for text in damaged {
        std::fs::write(&file, text).expect("write");
        let failure = RuntimeHosts::open(group(&file, &[443], &[])).expect_err("refused");
        assert!(refused_code(&failure, "KY2220"), "{text}: {failure}");
    }
}

#[test]
fn runtime_host_groups_refuse_wrong_settings() {
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    let ports: Vec<u16> = (1..=17).collect();
    let wrong = [
        RuntimeHostGroup::new("Partners", &[443], 4, &[], file.clone()),
        RuntimeHostGroup::new("", &[443], 4, &[], file.clone()),
        RuntimeHostGroup::new("partners", &[], 4, &[], file.clone()),
        RuntimeHostGroup::new("partners", &[0], 4, &[], file.clone()),
        RuntimeHostGroup::new("partners", &ports, 4, &[], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 0, &[], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 257, &[], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 4, &["8.8.8.0/24"], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 4, &["127.0.0.0/8"], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 4, &["169.254.0.0/16"], file.clone()),
        RuntimeHostGroup::new("partners", &[443], 4, &["not a network"], file.clone()),
    ];
    for result in wrong {
        let failure = result.expect_err("refused");
        assert!(refused_code(&failure, "KY2220"), "{failure}");
    }
}

#[test]
fn runtime_hosts_do_not_mix_two_changes_made_at_once() {
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    let runtime = Arc::new(opened(&file, &[443], &[]));
    let first = vec![
        entry("a.partner.example", 443),
        entry("b.partner.example", 443),
    ];
    let second = vec![
        entry("c.partner.example", 443),
        entry("d.partner.example", 443),
    ];
    let workers: Vec<_> = [first.clone(), second.clone()]
        .into_iter()
        .map(|list| {
            let runtime = Arc::clone(&runtime);
            std::thread::spawn(move || {
                for _ in 0..50 {
                    runtime.replace(CALLER, &list).expect("replaced");
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("worker");
    }

    let memory_first = runtime.allows("a.partner.example", 443);
    let reopened = opened(&file, &[443], &[]);

    assert_eq!(runtime.allows("b.partner.example", 443), memory_first);
    assert_eq!(runtime.allows("c.partner.example", 443), !memory_first);
    assert_eq!(runtime.allows("d.partner.example", 443), !memory_first);
    assert_eq!(reopened.allows("a.partner.example", 443), memory_first);
    assert_eq!(reopened.allows("c.partner.example", 443), !memory_first);
}

#[tokio::test]
async fn runtime_hosts_reach_a_marked_loopback_entry_when_the_group_allows_it() {
    let port = answering_service(address("127.0.0.1")).await;
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(local_group(&list_file(&folder), &[port]));
    runtime
        .replace(CALLER, &[marked("127.0.0.1", port)])
        .expect("added");

    let reply = answer_through(rules(&runtime, &[]), "127.0.0.1", port).await;

    assert!(reply.ends_with("reached"), "{reply}");
}

#[test]
fn runtime_hosts_refuse_a_marked_entry_when_the_group_does_not_allow_it() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = opened(&list_file(&folder), &[9000], &[]);

    let refused = runtime.replace(CALLER, &[marked("127.0.0.1", 9000)]);

    assert!(refused.is_err_and(|failure| refused_code(&failure, "KY2221")));
    assert!(!runtime.allows("127.0.0.1", 9000));
}

#[test]
fn runtime_hosts_refuse_an_unmarked_loopback_entry_in_a_group_that_allows_marks() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = local_group(&list_file(&folder), &[9000]);

    let refused = runtime.replace(CALLER, &[entry("127.0.0.1", 9000)]);

    assert!(refused.is_err_and(|failure| refused_code(&failure, "KY2221")));
}

#[test]
fn runtime_hosts_refuse_a_metadata_address_even_when_it_is_marked() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = local_group(&list_file(&folder), &[80]);
    for host in [
        "169.254.169.254",
        "::ffff:169.254.169.254",
        "fd00:ec2::254",
        "100.100.100.200",
        "0.0.0.0",
        "::",
    ] {
        let refused = runtime.replace(CALLER, &[marked(host, 80)]);
        assert!(
            refused.is_err_and(|failure| refused_code(&failure, "KY2221")),
            "{host}"
        );
    }
}

#[tokio::test]
async fn runtime_hosts_refuse_a_name_that_answers_loopback_unless_that_entry_is_marked() {
    let port = answering_service(address("127.0.0.1")).await;
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(local_group(&list_file(&folder), &[port]));
    runtime
        .replace(
            CALLER,
            &[
                entry(ADDED_HOST, port),
                marked("store.partner.example", port),
            ],
        )
        .expect("added");
    let loopback = [address("127.0.0.1")];

    let unmarked = answer_through(rules(&runtime, &loopback), ADDED_HOST, port).await;
    let marked_reply =
        answer_through(rules(&runtime, &loopback), "store.partner.example", port).await;

    assert!(unmarked.starts_with("HTTP/1.1 403"), "{unmarked}");
    assert!(marked_reply.ends_with("reached"), "{marked_reply}");
}

#[tokio::test]
async fn runtime_hosts_refuse_a_marked_name_that_answers_a_metadata_address() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = Arc::new(local_group(&list_file(&folder), &[80]));
    runtime
        .replace(CALLER, &[marked(ADDED_HOST, 80)])
        .expect("added");
    for answer in ["169.254.169.254", "::ffff:169.254.169.254", "fd00:ec2::254"] {
        let reply = answer_through(rules(&runtime, &[address(answer)]), ADDED_HOST, 80).await;
        assert!(reply.starts_with("HTTP/1.1 403"), "{answer}: {reply}");
    }
}

#[test]
fn runtime_hosts_refuse_an_address_written_as_a_number_or_in_octal() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = local_group(&list_file(&folder), &[443]);
    for host in [
        "2130706433",
        "0177.0.0.1",
        "0x7f000001",
        "0x7f.0.0.1",
        "127.1",
    ] {
        let unmarked = runtime.replace(CALLER, &[entry(host, 443)]);
        let marked_entry = runtime.replace(CALLER, &[marked(host, 443)]);
        assert!(unmarked.is_err(), "{host}");
        assert!(marked_entry.is_err(), "{host}");
    }
}

#[test]
fn runtime_hosts_compare_a_name_without_its_trailing_dot_or_case() {
    let folder = tempfile::tempdir().expect("folder");
    let runtime = opened(&list_file(&folder), &[443], &[]);

    runtime
        .replace(CALLER, &[entry("API.Partner.Example.", 443)])
        .expect("added");

    assert!(runtime.allows(ADDED_HOST, 443));
    assert!(runtime.allows("api.partner.example.", 443));
    assert!(runtime.allows("API.PARTNER.EXAMPLE", 443));
}

#[test]
fn runtime_hosts_keep_the_mark_across_a_restart() {
    let folder = tempfile::tempdir().expect("folder");
    let file = list_file(&folder);
    local_group(&file, &[9000])
        .replace(CALLER, &[marked("127.0.0.1", 9000)])
        .expect("added");

    let reopened = local_group(&file, &[9000]);

    assert!(reopened.allows("127.0.0.1", 9000));
    assert!(RuntimeHosts::open(group(&file, &[9000], &[])).is_err());
}
