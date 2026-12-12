use crate::backend_support::TestResult;
use crate::handler_toolchain::HandlerToolchain;
use crate::served_project::ProbeProject;
use std::error::Error;

struct HopHeaderProbe;

impl HopHeaderProbe {
    const CONTROLLER_PATH: &'static str = "server/controllers/HopsController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/hops')\n@Public\nexport class HopsController {\n  @GetRoute\n  get(request) {\n    return { connection: request.headers.get('connection'), keepAlive: request.headers.get('keep-alive'), names: [...request.headers.keys()] }\n  }\n}\n";
    const ROUTE: &'static str = "/hops";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const KEEP_ALIVE: &'static str = "timeout=5";
    const HIDDEN_CONNECTION: (&'static str, &'static str) =
        ("x-tachyon-framing-connection", "close");
    const HIDDEN_KEEP_ALIVE: (&'static str, &'static str) =
        ("x-tachyon-framing-keep-alive", Self::KEEP_ALIVE);
    const CONNECTION_SEEN: &'static str = r#""connection":"close""#;
    const KEEP_ALIVE_SEEN: &'static str = r#""keepAlive":"timeout=5""#;
    const NO_KEEP_ALIVE_SEEN: &'static str = r#""keepAlive":null"#;
    const FRAMING_PREFIX: &'static str = "x-tachyon-framing";
    const FORGED: &'static str = "forged";

    fn node_is_ready() -> bool {
        HandlerToolchain::checked(Self::NODE, Self::VERSION_FLAG)
    }

    fn answers(requests: &[&[(&str, &str)]]) -> Result<Vec<String>, Box<dyn Error>> {
        let project = ProbeProject::server_only(&[(Self::CONTROLLER_PATH, Self::CONTROLLER)])?;
        let (_backend, port) = project.ready(&[])?;
        let mut answers = Vec::new();
        for headers in requests {
            answers.push(project.get(port, Self::ROUTE, headers)?);
        }
        Ok(answers)
    }
}

#[test]
fn a_handler_behind_the_frontend_sees_the_client_connection_headers() -> TestResult {
    if !HopHeaderProbe::node_is_ready() {
        return Ok(());
    }
    let answers = HopHeaderProbe::answers(&[
        &[
            HopHeaderProbe::HIDDEN_CONNECTION,
            HopHeaderProbe::HIDDEN_KEEP_ALIVE,
        ],
        &[HopHeaderProbe::HIDDEN_CONNECTION],
    ])?;
    let [closing, again] = answers.as_slice() else {
        return Err(format!("two answers expected: {answers:?}").into());
    };
    assert!(
        closing.contains(HopHeaderProbe::CONNECTION_SEEN),
        "{closing}"
    );
    assert!(
        closing.contains(HopHeaderProbe::KEEP_ALIVE_SEEN),
        "{closing}"
    );
    assert!(again.contains(HopHeaderProbe::CONNECTION_SEEN), "{again}");
    assert!(!again.contains(HopHeaderProbe::KEEP_ALIVE), "{again}");
    Ok(())
}

#[test]
fn framing_headers_a_client_forges_never_reach_the_handler() -> TestResult {
    if !HopHeaderProbe::node_is_ready() {
        return Ok(());
    }
    let answers = HopHeaderProbe::answers(&[&[HopHeaderProbe::HIDDEN_CONNECTION]])?;
    let [answer] = answers.as_slice() else {
        return Err(format!("one answer expected: {answers:?}").into());
    };
    assert!(answer.starts_with(ProbeProject::OK), "{answer}");
    assert!(answer.contains(HopHeaderProbe::CONNECTION_SEEN), "{answer}");
    assert!(
        answer.contains(HopHeaderProbe::NO_KEEP_ALIVE_SEEN),
        "{answer}"
    );
    assert!(!answer.contains(HopHeaderProbe::FRAMING_PREFIX), "{answer}");
    assert!(!answer.contains(HopHeaderProbe::FORGED), "{answer}");
    Ok(())
}
