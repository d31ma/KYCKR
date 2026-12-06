use std::error::Error;
use std::process::Command;

struct HelpNames;

impl HelpNames {
    fn help(arguments: &[&str]) -> Result<String, Box<dyn Error>> {
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(arguments)
            .output()?;
        Ok(String::from_utf8(output.stdout)?)
    }
}

#[test]
fn kyckr_help_names_yckr_k_and_the_two_command_flow() -> Result<(), Box<dyn Error>> {
    let root = HelpNames::help(&["--help"])?;
    let serve = HelpNames::help(&["serve", "--help"])?;
    let doctor = HelpNames::help(&["doctor", "--help"])?;
    assert!(
        root.contains("Usage: yckr --k [OPTIONS] [COMMAND]"),
        "{root}"
    );
    assert!(serve.contains("Usage: yckr --k serve"), "{serve}");
    assert!(
        serve.contains("  yckr --k serve <root>     the backend"),
        "{serve}"
    );
    assert!(
        serve.contains("  yckr --kw serve <root>    the frontend"),
        "{serve}"
    );
    assert!(
        serve.contains("Or run both with one command: yckr --kw --k serve <root>"),
        "{serve}"
    );
    assert!(doctor.contains("checked by yckr --kw doctor"), "{doctor}");
    Ok(())
}
