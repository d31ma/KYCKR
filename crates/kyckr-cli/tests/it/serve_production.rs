use crate::windows_egress::WindowsEgress;
use crate::windows_serve::WindowsServe;
use std::error::Error;

struct ProductionServe;

impl ProductionServe {
    const REFUSAL: &'static str = "KY2113";
}

#[test]
fn a_production_kyckr_serve_refuses_where_handlers_cannot_be_confined() -> Result<(), Box<dyn Error>>
{
    let mut serve = WindowsServe::new()?;
    let mut command = serve.command(&[WindowsServe::PRODUCTION]);
    command.env_remove(WindowsServe::ENFORCEMENT);
    serve.start(command)?;
    let (status, text) = serve.ended(WindowsServe::WAIT)?;
    assert!(!status.success(), "{text}");
    assert!(text.contains(ProductionServe::REFUSAL), "{text}");
    assert!(!text.contains(WindowsServe::READY), "{text}");
    Ok(())
}

#[test]
fn a_production_kyckr_serve_starts_with_proxy_enforcement_where_handlers_cannot_be_confined()
-> Result<(), Box<dyn Error>> {
    let mut serve = WindowsServe::new()?;
    let mut command = serve.command(&[WindowsServe::PRODUCTION]);
    WindowsEgress::proxied_where_unconfinable(&mut command);
    serve.start(command)?;
    let ready = serve.wait_for(WindowsServe::READY, WindowsServe::WAIT)?;
    assert!(ready.contains(WindowsServe::READY), "{ready}");
    Ok(())
}
