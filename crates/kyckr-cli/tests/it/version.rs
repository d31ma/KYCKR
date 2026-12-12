use std::error::Error;
use std::process::Command;

struct VersionFlags;

impl VersionFlags {
    const LONG: &'static str = "--version";
    const SHORT: &'static str = "-v";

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
fn both_version_flags_print_the_release_version() -> Result<(), Box<dyn Error>> {
    let long = VersionFlags::printed(VersionFlags::LONG)?;
    let short = VersionFlags::printed(VersionFlags::SHORT)?;
    assert_eq!(long.trim(), yckr_contracts::PRODUCT_VERSION);
    assert_eq!(short.trim(), yckr_contracts::PRODUCT_VERSION);
    Ok(())
}
