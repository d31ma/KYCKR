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
