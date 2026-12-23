use std::error::Error;
use std::process::Command;

struct VersionFlags;

impl VersionFlags {
    const LONG: &'static str = "--version";
    const SHORT: &'static str = "-v";
    const COMMIT_QUERY: [&'static str; 3] = ["rev-parse", "--short=12", "HEAD"];

    fn repository_commit() -> Option<String> {
        let output = Command::new("git")
            .args(Self::COMMIT_QUERY)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .ok()?;
        let commit = String::from_utf8(output.stdout).ok()?;
        output.status.success().then(|| commit.trim().to_owned())
    }

    fn printed(flag: &str) -> Result<String, Box<dyn Error>> {
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg(flag)
            .output()?;
        assert!(
            output.status.success(),
            "{flag}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(String::from_utf8(output.stdout)?)
    }
}

#[test]
fn both_version_flags_print_the_release_version_and_the_commit() -> Result<(), Box<dyn Error>> {
    let long = VersionFlags::printed(VersionFlags::LONG)?;
    let short = VersionFlags::printed(VersionFlags::SHORT)?;
    let commit = VersionFlags::repository_commit();
    let expected = yckr_contracts::BuildCommit::version_text(commit.as_deref());
    assert_eq!(long.trim(), expected);
    assert_eq!(short.trim(), expected);
    Ok(())
}
