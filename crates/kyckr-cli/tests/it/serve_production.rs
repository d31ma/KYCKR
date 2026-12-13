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
    WindowsEgress::proxied(&mut command, serve.root())?;
    serve.start(command)?;
    let ready = serve.wait_for(WindowsServe::READY, WindowsServe::WAIT)?;
    assert!(ready.contains(WindowsServe::READY), "{ready}");
    Ok(())
}

struct WindowsFloor;

impl WindowsFloor {
    const APPLICATION_PATH: &'static str = "server/application.json";
    const DRIVER_NAME: &'static str = "firecracker-driver.exe";
    const ISOLATION_REFUSED: &'static str = "KY2010";
    const FLOOR_FLAG: &'static str = "--isolation-floor";
    const FIRECRACKER: &'static str = "firecracker";

    fn ended_with(
        serve: &mut WindowsServe,
        isolation: &serde_json::Value,
    ) -> Result<String, Box<dyn Error>> {
        let application = serde_json::json!({"handlers": {"isolation": isolation}});
        let path = serve.root().join(Self::APPLICATION_PATH);
        std::fs::create_dir_all(path.parent().ok_or("no server folder")?)?;
        std::fs::write(path, application.to_string())?;
        let mut command = serve.command(&[Self::FLOOR_FLAG, Self::FIRECRACKER]);
        WindowsEgress::proxied(&mut command, serve.root())?;
        serve.start(command)?;
        let (status, text) = serve.ended(WindowsServe::WAIT)?;
        assert!(!status.success(), "{text}");
        assert!(text.contains(Self::ISOLATION_REFUSED), "{text}");
        assert!(!text.contains(WindowsServe::READY), "{text}");
        Ok(text)
    }

    fn driver(serve: &WindowsServe) -> Result<String, Box<dyn Error>> {
        let driver = serve.root().join(Self::DRIVER_NAME);
        std::fs::write(&driver, "driver")?;
        Ok(driver.to_string_lossy().into_owned())
    }
}

#[test]
fn a_warm_project_under_a_firecracker_floor_stops_before_ready_on_windows()
-> Result<(), Box<dyn Error>> {
    let mut serve = WindowsServe::new()?;
    let text = WindowsFloor::ended_with(&mut serve, &serde_json::json!({"mode": "warm"}))?;
    assert!(text.contains("'warm'"), "{text}");
    assert!(text.contains("'firecracker'"), "{text}");
    Ok(())
}

#[test]
fn a_firecracker_project_is_refused_on_windows() -> Result<(), Box<dyn Error>> {
    let mut serve = WindowsServe::new()?;
    let driver = WindowsFloor::driver(&serve)?;
    let isolation = serde_json::json!({
        "mode": WindowsFloor::FIRECRACKER,
        "firecracker": {"driver": driver}
    });
    let text = WindowsFloor::ended_with(&mut serve, &isolation)?;
    assert!(text.contains("refused on Windows"), "{text}");
    Ok(())
}
