use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::fake_launcher::{FakeLauncher, LauncherConnection};
use crate::process_tree::ProcessTree;
use std::error::Error;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::process::Stdio;
use std::time::Duration;
use yckr_contracts::{LauncherErrorCode, LauncherMessage, ProductName, ProductState};

pub(crate) struct ControlledBackend {
    pub(crate) backend: RunningBackend,
    pub(crate) connection: LauncherConnection,
}

impl ControlledBackend {
    pub(crate) const GONE_SECONDS: u64 = 30;
    pub(crate) const INPUT_ENDED_EXIT: i32 = 3;
    pub(crate) const INPUT_ENDED_SECONDS: u64 = 2;
    pub(crate) const CHILD_WAIT_SECONDS: u64 = 2;

    pub(crate) fn start(project: &BackendProject) -> Result<Self, Box<dyn Error>> {
        let mut command = project.command(&["--control", FakeLauncher::PIPES]);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut backend = RunningBackend::start(command)?;
        let stdin = backend.stdin()?;
        let stdout = backend.stdout()?;
        let connection = FakeLauncher::attach(stdin, stdout)?;
        Ok(Self {
            backend,
            connection,
        })
    }

    pub(crate) fn linked(project: &BackendProject) -> Result<(Self, String), Box<dyn Error>> {
        let mut controlled = Self::start(project)?;
        let _hello = controlled.connection.receive()?;
        controlled.connection.ready()?;
        let _starting = controlled.connection.receive_event()?;
        let ready = controlled.connection.receive_event()?;
        let address = ready.address.ok_or("the ready event has no address")?;
        Ok((controlled, address))
    }

    pub(crate) fn secret(project: &BackendProject) -> Result<String, Box<dyn Error>> {
        let record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(project.only_record()?)?)?;
        Ok(record["secret"]
            .as_str()
            .ok_or("the record has no secret")?
            .to_owned())
    }

    pub(crate) fn get_status(
        address: &str,
        secret: Option<&str>,
    ) -> Result<(u16, String), Box<dyn Error>> {
        Self::get(address, "/.yckr/status", secret)
    }

    pub(crate) fn get(
        address: &str,
        path: &str,
        secret: Option<&str>,
    ) -> Result<(u16, String), Box<dyn Error>> {
        let header = secret.map_or_else(String::new, |value| {
            format!("x-tachyon-backend-secret: {value}\r\n")
        });
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{header}Connection: close\r\n\r\n"
        )?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        let code = answer
            .split_whitespace()
            .nth(1)
            .ok_or("no status line")?
            .parse()?;
        let body = answer
            .split("\r\n\r\n")
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        Ok((code, body))
    }
}

#[test]
fn the_control_link_says_hello_reports_ready_and_obeys_status_and_shutdown() -> TestResult {
    let project = BackendProject::new()?;
    let mut controlled = ControlledBackend::start(&project)?;
    let LauncherMessage::Hello(hello) = controlled.connection.receive()? else {
        return Err("the first message is not hello".into());
    };
    assert_eq!(hello.product.name, ProductName::Kyckr);
    assert_eq!(hello.token, FakeLauncher::TOKEN);
    assert_eq!(hello.pid, controlled.backend.pid());
    assert_eq!(hello.supported_versions, vec![1]);
    controlled.connection.ready()?;
    let starting = controlled.connection.receive_event()?;
    let ready = controlled.connection.receive_event()?;
    let address = ready
        .address
        .clone()
        .ok_or("the ready event has no address")?;
    assert_eq!(starting.state, ProductState::Starting);
    assert_eq!(ready.state, ProductState::Ready);
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    controlled.connection.request("status_0001", "status")?;
    let LauncherMessage::Response(response) = controlled.connection.receive()? else {
        return Err("status got no response".into());
    };
    assert_eq!(response.request_id, "status_0001");
    assert_eq!(response.output.product, ProductName::Kyckr);
    assert_eq!(response.output.state, ProductState::Ready);
    assert_eq!(response.output.address.as_deref(), Some(address.as_str()));
    assert_eq!(response.output.linked, None);
    controlled.connection.request("restart_0002", "restart")?;
    let LauncherMessage::Error(error) = controlled.connection.receive()? else {
        return Err("an unknown operation got no error".into());
    };
    assert_eq!(error.code, LauncherErrorCode::UnknownOperation);
    assert_eq!(error.request_id.as_deref(), Some("restart_0002"));
    controlled.connection.shutdown(2_000)?;
    let stopping = controlled.connection.receive_event()?;
    assert_eq!(stopping.state, ProductState::Stopping);
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop after shutdown")?;
    assert_eq!(exited.code(), Some(0));
    assert!(project.records()?.is_empty(), "the record was left behind");
    assert!(
        controlled.connection.stray_lines().is_empty(),
        "{:?}",
        controlled.connection.stray_lines()
    );
    Ok(())
}

#[test]
fn the_status_route_answers_401_without_the_secret_and_200_with_it() -> TestResult {
    let project = BackendProject::new()?;
    let (mut controlled, address) = ControlledBackend::linked(&project)?;
    let secret = ControlledBackend::secret(&project)?;
    let (missing, _body) = ControlledBackend::get_status(&address, None)?;
    let (wrong, _body) = ControlledBackend::get_status(&address, Some(FakeLauncher::TOKEN))?;
    let (allowed, body) = ControlledBackend::get_status(&address, Some(&secret))?;
    let status: serde_json::Value = serde_json::from_str(&body)?;
    assert_eq!(missing, 401);
    assert_eq!(wrong, 401);
    assert_eq!(allowed, 200, "{body}");
    assert_eq!(status["product"], "kyckr");
    assert_eq!(status["state"], "serving");
    assert!(status.get("commit").is_none(), "{body}");
    let linked = controlled.connection.receive_event()?;
    assert_eq!(linked.state, ProductState::Serving);
    assert_eq!(linked.detail.as_deref(), Some("frontend linked"));
    controlled
        .backend
        .wait_for("yckr: frontend linked", Duration::from_secs(10))?;
    controlled.connection.close();
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop at the end of stdin")?;
    assert_eq!(exited.code(), Some(ControlledBackend::INPUT_ENDED_EXIT));
    assert!(project.records()?.is_empty(), "the record was left behind");
    Ok(())
}

#[test]
fn a_frontend_that_stops_polling_is_reported_gone_after_three_missed_polls() -> TestResult {
    let project = BackendProject::new()?;
    let (mut controlled, address) = ControlledBackend::linked(&project)?;
    let secret = ControlledBackend::secret(&project)?;
    let (allowed, _body) = ControlledBackend::get_status(&address, Some(&secret))?;
    let linked = controlled.connection.receive_event()?;
    let gone = controlled.connection.receive_event()?;
    assert_eq!(allowed, 200);
    assert_eq!(linked.detail.as_deref(), Some("frontend linked"));
    assert_eq!(gone.state, ProductState::Ready);
    assert_eq!(gone.detail.as_deref(), Some("frontend gone"));
    controlled.backend.wait_for(
        "yckr: frontend gone",
        Duration::from_secs(ControlledBackend::GONE_SECONDS),
    )?;
    controlled.connection.close();
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop at the end of stdin")?;
    assert_eq!(exited.code(), Some(ControlledBackend::INPUT_ENDED_EXIT));
    Ok(())
}

#[test]
fn a_launcher_that_goes_away_ends_kyckr_with_exit_three() -> TestResult {
    let project = BackendProject::new()?;
    let (mut controlled, _address) = ControlledBackend::linked(&project)?;
    controlled.connection.go_away();
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop when the launcher went away")?;
    assert_eq!(exited.code(), Some(ControlledBackend::INPUT_ENDED_EXIT));
    assert!(project.records()?.is_empty(), "the record was left behind");
    Ok(())
}

#[test]
fn the_end_of_stdin_without_shutdown_ends_kyckr_with_exit_three_and_leaves_no_child() -> TestResult
{
    let project = BackendProject::new()?;
    let (mut controlled, address) = ControlledBackend::linked(&project)?;
    let secret = ControlledBackend::secret(&project)?;
    let (items, _body) = ControlledBackend::get(&address, "/items", Some(&secret))?;
    let tree = ProcessTree::with_descendants(controlled.backend.pid())?;
    controlled.connection.close();
    let exited = controlled
        .backend
        .exit_within(Duration::from_secs(ControlledBackend::INPUT_ENDED_SECONDS))?;
    let children = tree.get(1..).unwrap_or_default();
    let left = ProcessTree::left_running(
        children,
        Duration::from_secs(ControlledBackend::CHILD_WAIT_SECONDS),
    )?;
    assert_eq!(items, 200);
    assert!(!children.is_empty(), "kyckr started no child: {tree:?}");
    assert_eq!(
        exited.and_then(|status| status.code()),
        Some(ControlledBackend::INPUT_ENDED_EXIT)
    );
    assert!(left.is_empty(), "children left running: {left:?}");
    assert!(project.records()?.is_empty(), "the record was left behind");
    Ok(())
}

#[test]
fn a_shutdown_then_the_end_of_stdin_still_ends_kyckr_with_exit_zero() -> TestResult {
    let project = BackendProject::new()?;
    let (mut controlled, _address) = ControlledBackend::linked(&project)?;
    controlled.connection.shutdown(2_000)?;
    controlled.connection.close();
    let stopping = controlled.connection.receive_event()?;
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop after shutdown")?;
    assert_eq!(stopping.state, ProductState::Stopping);
    assert_eq!(exited.code(), Some(0));
    Ok(())
}

#[test]
fn a_launcher_that_refuses_the_token_stops_kyckr_with_exit_one() -> TestResult {
    let project = BackendProject::new()?;
    let mut controlled = ControlledBackend::start(&project)?;
    let _hello = controlled.connection.receive()?;
    controlled
        .connection
        .send(&LauncherMessage::Error(yckr_contracts::LauncherError::new(
            1,
            None,
            LauncherErrorCode::BadToken,
            "the control token does not match",
        )))?;
    controlled.backend.wait_for(
        "The control connection to the launcher failed",
        Duration::from_secs(30),
    )?;
    let exited = controlled
        .backend
        .exited()?
        .ok_or("kyckr did not stop after bad_token")?;
    assert_eq!(exited.code(), Some(1));
    assert!(project.records()?.is_empty());
    Ok(())
}

#[test]
fn kyckr_serve_listens_on_the_port_it_is_given() -> TestResult {
    let project = BackendProject::new()?;
    let port = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port();
    let port_text = port.to_string();
    let (backend, address) =
        RunningBackend::ready(project.command(&["--port", port_text.as_str()]))?;
    assert_eq!(address, format!("127.0.0.1:{port}"));
    let status = backend.stop()?;
    assert!(status.success(), "{status}");
    Ok(())
}

#[test]
fn kyckr_serve_refuses_an_address_given_to_control_before_stdin_is_read() -> TestResult {
    let project = BackendProject::new()?;
    let mut command = project.command(&["--control", "192.0.2.1:9"]);
    command.stdin(Stdio::piped());
    let mut backend = RunningBackend::start(command)?;
    let stdin = backend.stdin()?;
    let exited = backend
        .exited()?
        .ok_or("kyckr did not exit for an address given to --control")?;
    let refusal = backend.wait_for(
        "--control takes only stdio",
        Duration::from_secs(RunningBackend::REFUSAL_SECONDS),
    );
    assert_eq!(exited.code(), Some(1), "{refusal:?}");
    assert!(refusal.is_ok(), "{refusal:?}");
    assert!(project.records()?.is_empty());
    drop(stdin);
    Ok(())
}
