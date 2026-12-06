use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct KeyFileCase {
    workspace: tempfile::TempDir,
}

impl KeyFileCase {
    const SECRET: &'static str = "fixture_token_not_a_secret_0000000000000000";
    const KEY_FILE: &'static str = "backend.key";
    const USERS: &'static str = "S-1-5-32-545";
    const REFUSED: &'static str = "was refused";
    const NO_PROJECT: &'static str = "YC1002";

    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            workspace: tempfile::tempdir()?,
        })
    }

    fn owner_only_key(&self) -> Result<PathBuf, Box<dyn Error>> {
        let path = self.workspace.path().join(Self::KEY_FILE);
        std::fs::write(&path, Self::SECRET)?;
        let user = std::env::var("USERNAME")?;
        Self::icacls(&path, &["/setowner", &user])?;
        Self::icacls(&path, &["/inheritance:r", "/grant:r", &format!("{user}:R")])?;
        Ok(path)
    }

    fn shared_key(&self) -> Result<PathBuf, Box<dyn Error>> {
        let path = self.owner_only_key()?;
        Self::icacls(&path, &["/grant", &format!("*{}:R", Self::USERS)])?;
        Ok(path)
    }

    fn icacls(path: &Path, arguments: &[&str]) -> Result<(), Box<dyn Error>> {
        let output = Command::new("icacls").arg(path).args(arguments).output()?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!("icacls {arguments:?} failed: {output:?}").into())
    }

    fn serve(&self, key: &Path) -> Result<Output, Box<dyn Error>> {
        Ok(Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg("serve")
            .arg(self.workspace.path())
            .arg("--key-file")
            .arg(key)
            .env("LOCALAPPDATA", self.workspace.path())
            .output()?)
    }

    fn text(output: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }
}

#[test]
fn a_key_file_other_users_can_read_is_refused_on_windows() -> Result<(), Box<dyn Error>> {
    let case = KeyFileCase::new()?;
    let output = case.serve(&case.shared_key()?)?;
    let text = KeyFileCase::text(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains(KeyFileCase::REFUSED), "{text}");
    assert!(text.contains(KeyFileCase::USERS), "{text}");
    assert!(!text.contains(KeyFileCase::SECRET), "{text}");
    Ok(())
}

#[test]
fn an_owner_only_key_file_is_accepted_on_windows() -> Result<(), Box<dyn Error>> {
    let case = KeyFileCase::new()?;
    let output = case.serve(&case.owner_only_key()?)?;
    let text = KeyFileCase::text(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains(KeyFileCase::NO_PROJECT), "{text}");
    assert!(!text.contains(KeyFileCase::REFUSED), "{text}");
    assert!(!text.contains(KeyFileCase::SECRET), "{text}");
    Ok(())
}
