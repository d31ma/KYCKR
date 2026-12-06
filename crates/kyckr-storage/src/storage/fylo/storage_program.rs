use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use yckr_core::external_command::run_sync;

pub struct StorageProgram;

impl StorageProgram {
    pub const NAMES: [&'static str; 2] = ["byckr", "fylo"];
    const VERSION: &'static str = "version";
    const VERSION_LIMIT: Duration = Duration::from_secs(5);
    const VERSION_OUTPUT_BYTES: usize = 4_096;

    #[must_use]
    pub fn name() -> &'static str {
        static CHOSEN: OnceLock<&'static str> = OnceLock::new();
        CHOSEN.get_or_init(Self::first_that_runs)
    }

    fn first_that_runs() -> &'static str {
        Self::first_runnable(&Self::NAMES)
    }

    fn first_runnable<'name>(names: &[&'name str]) -> &'name str {
        let first = names.first().copied().unwrap_or_default();
        names
            .iter()
            .copied()
            .find(|name| Self::runs(name))
            .unwrap_or(first)
    }

    fn runs(name: &str) -> bool {
        let mut command = Command::new(name);
        command.arg(Self::VERSION).stdin(Stdio::null());
        run_sync(
            &mut command,
            Self::VERSION_LIMIT,
            Self::VERSION_OUTPUT_BYTES,
        )
        .is_ok_and(|output| output.status.success())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::StorageProgram;
    use std::error::Error;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn program(folder: &Path, name: &str, body: &str) -> Result<String, Box<dyn Error>> {
        let path = folder.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n"))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        Ok(path.to_string_lossy().into_owned())
    }

    #[test]
    fn a_version_check_that_hangs_ends_at_its_limit() -> Result<(), Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let slow = program(folder.path(), "slow-byckr", "exec sleep 30")?;
        let started = Instant::now();
        assert!(!StorageProgram::runs(&slow));
        assert!(
            started.elapsed() < Duration::from_secs(8),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    fn chosen(second_body: &str) -> Result<(String, String, String), Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let slow = program(folder.path(), "slow-byckr", "exec sleep 30")?;
        let second = program(folder.path(), "second-fylo", second_body)?;
        let chosen = StorageProgram::first_runnable(&[slow.as_str(), second.as_str()]).to_owned();
        Ok((chosen, slow, second))
    }

    #[test]
    fn a_hanging_first_name_falls_back_to_the_next_name_that_answers() -> Result<(), Box<dyn Error>>
    {
        let (chosen, _slow, working) = chosen("exit 0")?;
        assert_eq!(chosen, working);
        Ok(())
    }

    #[test]
    fn when_no_name_answers_the_first_name_is_kept() -> Result<(), Box<dyn Error>> {
        let (chosen, slow, _failing) = chosen("exit 1")?;
        assert_eq!(chosen, slow);
        Ok(())
    }
}
