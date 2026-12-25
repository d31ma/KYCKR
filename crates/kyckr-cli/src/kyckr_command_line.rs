use crate::backend_doctor_command::BackendDoctorCommand;
use crate::kyckr_command::KyckrCommand;
use crate::serve_command::ServeCommand;
use crate::serve_options::ServeOptions;
use crate::server_test_command::ServerTestCommand;
use clap::{CommandFactory, Parser};
use kyckr::{EgressLaunch, Failure};
use yckr_cli::{CacheCommand, CommandWords, DiagnosticFormat};
use yckr_contracts::BuildCommit;

#[derive(Debug, Parser)]
#[command(
    name = "kyckr",
    bin_name = "yckr --k",
    version = yckr_contracts::PRODUCT_VERSION,
    about = "KYCKR, the backend command set (run it as `yckr --k <command>`)",
    disable_version_flag = true
)]
pub struct KyckrCommandLine {
    #[arg(short = 'v', long = "version", global = true)]
    version: bool,
    #[arg(short = 'V', global = true, hide = true)]
    version_upper: bool,
    #[arg(long, global = true, value_enum, default_value_t = DiagnosticFormat::Human)]
    diagnostic_format: DiagnosticFormat,

    #[command(subcommand)]
    command: Option<KyckrCommand>,
}

impl KyckrCommandLine {
    pub async fn run() {
        EgressLaunch::run_if_requested();
        let cli = Self::parse();
        if cli.version || cli.version_upper {
            println!(
                "{}",
                BuildCommit::version_text(option_env!("PRODUCT_COMMIT"))
            );
            return;
        }
        let Some(command) = &cli.command else {
            let mut root = Self::command();
            let _ = root.print_help();
            println!();
            std::process::exit(1);
        };
        if let Err(failure) = Self::execute(command).await {
            cli.diagnostic_format
                .print_failure(&command.located(failure));
            std::process::exit(1);
        }
    }

    async fn execute(command: &KyckrCommand) -> Result<(), Failure> {
        match command {
            KyckrCommand::Handler { command } => {
                Box::pin(command.execute(CommandWords::YCKR)).await
            }
            KyckrCommand::Jobs { command } => Box::pin(command.execute()).await,
            KyckrCommand::Cache { command } => CacheCommand::run(command.as_ref()),
            KyckrCommand::Doctor { project, json } => BackendDoctorCommand::execute(project, *json),
            KyckrCommand::Test {
                project,
                coverage,
                profile,
            } => Box::pin(ServerTestCommand::execute(project, *coverage, profile)).await,
            KyckrCommand::Serve {
                project,
                production,
                port,
                key_file,
                control,
                profile,
                isolation_floor,
                egress_floor,
                allow_runtime_hosts,
            } => {
                let options = ServeOptions {
                    production: *production,
                    port: *port,
                    key_file: key_file.clone(),
                    control: control.clone(),
                    profiles: profile.clone(),
                    isolation_floor: isolation_floor.clone(),
                    egress_floor: egress_floor.clone(),
                    runtime_hosts: allow_runtime_hosts.clone(),
                };
                Box::pin(ServeCommand::execute(project, &options)).await
            }
        }
    }
}
