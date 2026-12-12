use crate::windows_serve::WindowsServe;
use std::error::Error;

fn stopped_quietly(wait_for_ready: bool) -> Result<(), Box<dyn Error>> {
    let mut serve = WindowsServe::new()?;
    let command = serve.command(&[]);
    serve.start(command)?;
    if wait_for_ready {
        serve.wait_for(WindowsServe::READY, WindowsServe::WAIT)?;
    } else {
        std::thread::sleep(WindowsServe::EARLY_STOP);
    }
    let children = serve.children()?;
    serve.send_ctrl_break()?;
    let (status, text) = serve.ended(WindowsServe::WAIT)?;
    std::thread::sleep(WindowsServe::SETTLE);
    let left = WindowsServe::still_running(&children)?;
    assert_ne!(status.code(), Some(WindowsServe::CONTROL_C_EXIT), "{text}");
    assert_eq!(status.code(), Some(0), "{text}");
    assert!(!text.contains(WindowsServe::FAILURE), "{text}");
    assert!(left.is_empty(), "children left running: {left:?}");
    Ok(())
}

#[test]
fn ctrl_break_during_the_start_of_kyckr_serve_stops_it_quietly() -> Result<(), Box<dyn Error>> {
    stopped_quietly(false)
}

#[test]
fn ctrl_break_after_kyckr_serve_got_ready_stops_it_quietly() -> Result<(), Box<dyn Error>> {
    stopped_quietly(true)
}
