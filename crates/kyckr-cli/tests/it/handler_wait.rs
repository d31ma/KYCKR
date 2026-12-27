use std::error::Error;
use std::io::Read as _;
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant};

pub(crate) struct HandlerWait;

impl HandlerWait {
    pub(crate) const START_LIMIT: Duration = Duration::from_mins(3);
    const POLL: Duration = Duration::from_millis(20);

    pub(crate) fn until_reached(child: &mut Child, reached: &Path) -> Result<(), Box<dyn Error>> {
        let deadline = Instant::now() + Self::START_LIMIT;
        while !reached.exists() && child.try_wait()?.is_none() && Instant::now() < deadline {
            std::thread::sleep(Self::POLL);
        }
        if reached.exists() {
            return Ok(());
        }
        child.kill()?;
        child.wait()?;
        let stderr = Self::stderr_of(child)?;
        Err(format!("the handler was not reached: {stderr}").into())
    }

    pub(crate) fn stderr_of(child: &mut Child) -> Result<String, Box<dyn Error>> {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            pipe.read_to_string(&mut stderr)?;
        }
        Ok(stderr)
    }
}
