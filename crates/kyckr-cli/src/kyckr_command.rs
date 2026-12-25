use crate::handler_command::HandlerCommand;
use crate::jobs_command::JobsCommand;
use clap::Subcommand;
use kyckr::Failure;
use std::path::{Path, PathBuf};
use yckr_cli::control::ControlTransport;
use yckr_cli::{CacheCommand, CommandWords};

#[derive(Debug, Subcommand)]
pub enum KyckrCommand {
    #[command(about = "Invoke and inspect supervised handlers")]
    Handler {
        #[command(subcommand)]
        command: Box<HandlerCommand>,
    },
    #[command(
        about = "List or stop the jobs of a running backend (needs the backend secret)",
        after_help = "Rules and states: docs/JOBS.md"
    )]
    Jobs {
        #[command(subcommand)]
        command: JobsCommand,
    },
    #[command(about = "Inspect or clear the installation cache")]
    Cache {
        #[command(subcommand)]
        command: Option<CacheCommand>,
    },
    #[command(
        about = "Report whether this machine has the backend toolchains a project needs",
        after_help = "Exit status:\n  0  every backend toolchain the project needs is ready\n  1  a needed toolchain is missing or too old, or the project cannot be read\n\nThe client's toolchains are checked by yckr --kw doctor."
    )]
    Doctor {
        #[arg(help = "KYCKR project root", default_value = ".")]
        project: PathBuf,
        #[arg(
            help = "Emit the machine-readable report instead of the human summary",
            long
        )]
        json: bool,
    },
    #[command(
        about = "Run the server `Test` units under server/tests. It does not write composed types, a page artifact"
    )]
    Test {
        #[arg(help = "Project root holding server/tests", default_value = ".")]
        project: PathBuf,
        #[arg(
            help = "Fail when a public method of an annotated class no case names",
            long
        )]
        coverage: bool,
        #[arg(
            help = "Application profiles to apply, in order; later ones win. Without it, the test profile applies when server/application.test.json exists",
            long,
            value_delimiter = ',',
            value_name = "NAME"
        )]
        profile: Vec<String>,
    },
    #[command(
        about = "Serve the project's backend on loopback. It writes the rendezvous file a frontend reads, unless --key-file is given",
        after_help = CommandWords::TWO_COMMAND_FLOW
    )]
    Serve {
        #[arg(help = "Project root", default_value = ".")]
        project: PathBuf,
        #[arg(help = "Run as a production server", long)]
        production: bool,
        #[arg(help = "Loopback port to listen on; a free port when left out", long)]
        port: Option<u16>,
        #[arg(
            help = "Read the backend secret from this file (mode 0600) and write no rendezvous file",
            long
        )]
        key_file: Option<PathBuf>,
        #[arg(
            help = "Link to the launcher over standard input and standard output; the only value is stdio",
            long,
            value_name = "LINK"
        )]
        control: Option<ControlTransport>,
        #[arg(
            help = "Application profiles to apply, in order; later ones win (server/application.<profile>.json)",
            long,
            value_delimiter = ',',
            value_name = "NAME"
        )]
        profile: Vec<String>,
        #[arg(
            help = "The weakest handler isolation mode the operator allows; a project whose handlers.isolation.mode is weaker does not start",
            long,
            value_name = "MODE",
            default_value = "warm",
            value_parser = ["warm", "process", "firecracker"]
        )]
        isolation_floor: String,
        #[arg(
            help = "The weakest handler egress enforcement the operator allows (proxy is weaker than os); a project whose egress.enforcement is weaker does not start",
            long,
            value_name = "ENFORCEMENT",
            default_value = "os",
            value_parser = ["os", "proxy"]
        )]
        egress_floor: String,
        #[arg(
            help = "An outgoing.runtime group whose hosts a marked route may change at run time; repeat for more groups. A project that declares a group not named here does not start",
            long,
            value_name = "GROUP"
        )]
        allow_runtime_hosts: Vec<String>,
    },
}

impl KyckrCommand {
    pub fn located(&self, failure: Failure) -> Failure {
        Self::located_in(self.project(), failure)
    }

    fn located_in(project: Option<&Path>, failure: Failure) -> Failure {
        match project {
            Some(project) => failure.located(project),
            None => failure,
        }
    }

    fn project(&self) -> Option<&Path> {
        match self {
            Self::Handler { command } => Some(command.project()),
            Self::Jobs { command } => Some(command.project()),
            Self::Doctor { project, .. }
            | Self::Test { project, .. }
            | Self::Serve { project, .. } => Some(project),
            Self::Cache { .. } => None,
        }
    }
}
