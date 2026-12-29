use crate::backend_support::{RunningBackend, TestResult};
use std::process::{Command, Stdio};

struct SlowProgram;

impl SlowProgram {
    const NAME: &'static str = "sleep";
    const SECONDS: &'static str = "12";

    fn command() -> Command {
        let mut command = Command::new(Self::NAME);
        command.arg(Self::SECONDS).stderr(Stdio::piped());
        command
    }
}

#[test]
fn a_program_that_ends_after_twelve_seconds_counts_as_ended() -> TestResult {
    let mut backend = RunningBackend::start(SlowProgram::command())?;
    let exited = backend.exited()?;
    assert!(
        exited.is_some_and(|status| status.success()),
        "the wait gave up before the program ended: {exited:?}"
    );
    Ok(())
}
