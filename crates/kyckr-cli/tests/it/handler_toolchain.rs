use crate::test_requirements::TestRequirements;
use std::process::{Command, Stdio};

pub(crate) struct HandlerToolchain;

impl HandlerToolchain {
    pub(crate) const PYTHON: &'static str = if cfg!(windows) { "python" } else { "python3" };
    const INSTALLED_IN_CI: [&'static str; 15] = [
        "php-cgi", "groovyc", "kotlinc", "dart", "lua", "go", "ruby", "rustc", "cargo", "node",
        "bun", "clang++", "dotnet", "javac", "python3",
    ];
    const WINDOWS_SHELL: &'static str = "cmd";
    const WINDOWS_SHELL_RUN: [&'static str; 2] = ["/D", "/C"];

    pub(crate) fn checked(program: &str, flag: &str) -> bool {
        let required = [
            TestRequirements::is_ci(),
            Self::INSTALLED_IN_CI.contains(&program),
        ] == [true, true];
        Self::found_where_required(program, flag, required)
    }

    pub(crate) fn checked_on_unix(program: &str, flag: &str) -> bool {
        let required = [cfg!(unix), TestRequirements::is_ci()] == [true, true];
        Self::found_where_required(program, flag, required)
    }

    fn found_where_required(program: &str, flag: &str, required: bool) -> bool {
        let found = Self::runs(program, flag);
        assert!(
            [required, found] != [true, false],
            "{program} is installed in CI, so this test must run there instead of skipping"
        );
        if !found {
            eprintln!("skipping: {program} is not installed");
        }
        found
    }

    fn runs(program: &str, flag: &str) -> bool {
        [Some(Command::new(program)), Self::shell_command(program)]
            .into_iter()
            .flatten()
            .any(|mut command| Self::succeeds(command.arg(flag)))
    }

    fn succeeds(command: &mut Command) -> bool {
        command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn shell_command(program: &str) -> Option<Command> {
        cfg!(windows).then(|| {
            let mut shell = Command::new(Self::WINDOWS_SHELL);
            shell.args(Self::WINDOWS_SHELL_RUN).arg(program);
            shell
        })
    }
}
