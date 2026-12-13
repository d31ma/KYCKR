use crate::backend_support::RunningBackend;
use crate::served_project::ProbeProject;
use std::error::Error;

struct CredentialProbe;

impl CredentialProbe {
    const CANARY: &'static str = "secret-canary";
    const APPLICATION_PATH: &'static str = "server/application.json";
    const APPLICATION: &'static str =
        r#"{"datasource":{"password":"secret-canary"},"unexpected":"secret-canary"}"#;
    const LITERAL_CREDENTIAL: &'static str = "YC2010";
}

#[test]
fn a_literal_credential_in_the_application_file_is_refused_before_ready()
-> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&[(
        CredentialProbe::APPLICATION_PATH,
        CredentialProbe::APPLICATION,
    )])?;
    let refusal = ProbeProject::refusal(project.command(&[]))?;
    assert!(refusal.starts_with(ProbeProject::EXIT_ONE), "{refusal}");
    assert!(
        refusal.contains(CredentialProbe::LITERAL_CREDENTIAL),
        "{refusal}"
    );
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    assert!(!refusal.contains(CredentialProbe::CANARY), "{refusal}");
    Ok(())
}

struct FloorProbe;

impl FloorProbe {
    const APPLICATION_PATH: &'static str = "server/application.json";
    const WARM_APPLICATION: &'static str = r#"{"handlers":{"isolation":{"mode":"warm"}}}"#;
    const FLOOR_REFUSED: &'static str = "KY2010";
    const CONTROLLER_PATH: &'static str = "server/controllers/FloorController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/floor')\n@Public\nexport class FloorController {\n  @GetRoute\n  async get() {\n    return 'ok'\n  }\n}\n";
}

#[test]
fn a_mode_weaker_than_the_isolation_floor_is_refused_before_ready() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&[
        (FloorProbe::APPLICATION_PATH, FloorProbe::WARM_APPLICATION),
        (FloorProbe::CONTROLLER_PATH, FloorProbe::CONTROLLER),
    ])?;
    let refusal = ProbeProject::refusal(project.command(&["--isolation-floor", "process"]))?;
    assert!(refusal.starts_with(ProbeProject::EXIT_ONE), "{refusal}");
    assert!(refusal.contains(FloorProbe::FLOOR_REFUSED), "{refusal}");
    assert!(refusal.contains("'warm'"), "{refusal}");
    assert!(refusal.contains("'process'"), "{refusal}");
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    Ok(())
}

#[test]
fn an_unknown_isolation_floor_is_refused() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&[])?;
    let refusal = ProbeProject::refusal(project.command(&["--isolation-floor", "container"]))?;
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    assert!(refusal.contains("container"), "{refusal}");
    Ok(())
}

struct EgressFloorProbe;

impl EgressFloorProbe {
    const APPLICATION_PATH: &'static str = "server/application.json";
    const PROXY_APPLICATION: &'static str = r#"{"egress":{"enforcement":"proxy"}}"#;
    const UNKNOWN_APPLICATION: &'static str = r#"{"egress":{"enforcement":"none"}}"#;
    const REFUSED: &'static str = "KY2113";
    const FLOOR_FLAG: &'static str = "--egress-floor";
    const CONTROLLER_PATH: &'static str = "server/controllers/EgressController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/egress')\n@Public\nexport class EgressController {\n  @GetRoute\n  async get() {\n    return 'ok'\n  }\n}\n";

    fn project(application: &str) -> Result<ProbeProject, Box<dyn Error>> {
        ProbeProject::server_only(&[
            (Self::APPLICATION_PATH, application),
            (Self::CONTROLLER_PATH, Self::CONTROLLER),
        ])
    }

    fn old_variable() -> String {
        ["YON", "EGRESS", "ENFORCEMENT"].join("_")
    }
}

#[test]
fn proxy_enforcement_is_refused_below_the_default_egress_floor() -> Result<(), Box<dyn Error>> {
    let project = EgressFloorProbe::project(EgressFloorProbe::PROXY_APPLICATION)?;
    let refusal = ProbeProject::refusal(project.plain_command(&[]))?;
    assert!(refusal.starts_with(ProbeProject::EXIT_ONE), "{refusal}");
    assert!(refusal.contains(EgressFloorProbe::REFUSED), "{refusal}");
    assert!(refusal.contains("'proxy'"), "{refusal}");
    assert!(refusal.contains("'os'"), "{refusal}");
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    Ok(())
}

#[test]
fn the_old_egress_variable_cannot_lower_the_floor() -> Result<(), Box<dyn Error>> {
    let project = EgressFloorProbe::project(EgressFloorProbe::PROXY_APPLICATION)?;
    let mut command = project.plain_command(&[]);
    command.env(EgressFloorProbe::old_variable(), "proxy");
    let refusal = ProbeProject::refusal(command)?;
    assert!(refusal.contains(EgressFloorProbe::REFUSED), "{refusal}");
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    Ok(())
}

#[test]
fn proxy_enforcement_starts_when_the_operator_allows_it() -> Result<(), Box<dyn Error>> {
    let project = EgressFloorProbe::project(EgressFloorProbe::PROXY_APPLICATION)?;
    let command = project.plain_command(&[EgressFloorProbe::FLOOR_FLAG, "proxy"]);
    let (backend, _port) = ProbeProject::port_or_refusal(command)??;
    drop(backend);
    Ok(())
}

#[test]
fn an_unknown_egress_enforcement_is_refused_before_ready() -> Result<(), Box<dyn Error>> {
    let project = EgressFloorProbe::project(EgressFloorProbe::UNKNOWN_APPLICATION)?;
    let refusal = ProbeProject::refusal(project.plain_command(&[]))?;
    assert!(refusal.contains(EgressFloorProbe::REFUSED), "{refusal}");
    assert!(refusal.contains("egress.enforcement"), "{refusal}");
    Ok(())
}

#[test]
fn an_unknown_egress_floor_is_refused() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&[])?;
    let command = project.plain_command(&[EgressFloorProbe::FLOOR_FLAG, "off"]);
    let refusal = ProbeProject::refusal(command)?;
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    assert!(refusal.contains("off"), "{refusal}");
    Ok(())
}
