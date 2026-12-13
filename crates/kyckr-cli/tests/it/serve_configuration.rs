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
