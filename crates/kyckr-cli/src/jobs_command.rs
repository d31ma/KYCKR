use crate::jobs_call::JobsCall;
use clap::Subcommand;
use kyckr::{Failure, KyckrCode};
use serde_json::Value;
use std::path::{Path, PathBuf};
use yckr_cli::CliFailure;

#[derive(Debug, Subcommand)]
pub enum JobsCommand {
    #[command(
        about = "List the jobs of the running backend: id, job, state and times",
        after_help = "The command finds the running backend through its rendezvous file and sends the backend secret. It never prints a job's input.\nTimes are seconds since 1970 (UTC); a job that has not started or ended shows -.\n\nRules and states: docs/JOBS.md"
    )]
    List {
        #[arg(
            help = "KYCKR project root of the running backend",
            default_value = "."
        )]
        project: PathBuf,
        #[arg(help = "Print the list as a JSON array instead of text", long)]
        json: bool,
    },
    #[command(
        about = "Stop one job of the running backend by its id",
        after_help = "A waiting job is marked stopped. A running job gets a stop signal, then its process group is ended.\nThe operator may stop a job of any name. Without the backend secret the backend answers 403.\n\nRules and states: docs/JOBS.md"
    )]
    Stop {
        #[arg(help = "The job id, as yckr --k jobs list prints it")]
        id: String,
        #[arg(
            help = "KYCKR project root of the running backend",
            default_value = "."
        )]
        project: PathBuf,
    },
}

impl JobsCommand {
    const LIST_PATH: &'static str = "/.yckr/jobs";
    const STOP_PATH: &'static str = "/.yckr/jobs/stop";
    const NO_JOBS: &'static str = "No jobs.";
    const EMPTY_TIME: &'static str = "-";
    const BAD_ANSWER: u16 = 1302;
    const BAD_ANSWER_HELP: &'static str =
        "The backend and this command may be different versions; use the same yckr for both.";

    pub async fn execute(&self) -> Result<(), Failure> {
        Box::pin(self.chosen()).await
    }

    #[must_use]
    pub fn project(&self) -> &Path {
        self.project_folder()
    }

    fn project_folder(&self) -> &Path {
        match self {
            Self::List { project, .. } | Self::Stop { project, .. } => project,
        }
    }

    async fn chosen(&self) -> Result<(), Failure> {
        match self {
            Self::List { project, json } => Self::list(project, *json).await,
            Self::Stop { id, project } => Self::stop(project, id).await,
        }
    }

    async fn list(project: &Path, json: bool) -> Result<(), Failure> {
        let call = JobsCall::connect(project)?;
        let body = call.get(Self::LIST_PATH).await?;
        let list = Self::parsed(&body)?;
        println!("{}", Self::list_text(&list, json));
        Ok(())
    }

    async fn stop(project: &Path, id: &str) -> Result<(), Failure> {
        let call = JobsCall::connect(project)?;
        let body = call.post(Self::STOP_PATH, id).await?;
        let record = Self::parsed(&body)?;
        println!("{}", Self::stop_line(&record));
        Ok(())
    }

    fn parsed(body: &str) -> Result<Value, Failure> {
        serde_json::from_str(body).map_err(|error| {
            CliFailure::coded(
                KyckrCode::from_number(Self::BAD_ANSWER),
                format!("The backend sent an answer that is not JSON: {error}"),
                Self::BAD_ANSWER_HELP,
            )
        })
    }

    fn list_text(list: &Value, json: bool) -> String {
        if json {
            return list.to_string();
        }
        Self::job_lines(list)
    }

    fn job_lines(list: &Value) -> String {
        let lines: Vec<String> = list
            .as_array()
            .map(|jobs| jobs.iter().map(Self::job_line).collect())
            .unwrap_or_default();
        Self::joined(&lines)
    }

    fn joined(lines: &[String]) -> String {
        if lines.is_empty() {
            return String::from(Self::NO_JOBS);
        }
        lines.join("\n")
    }

    fn job_line(job: &Value) -> String {
        format!(
            "{}  {}  {}  created {}  started {}  ended {}",
            Self::field(job, "id"),
            Self::field(job, "job"),
            Self::field(job, "state"),
            Self::field(job, "created"),
            Self::field(job, "started"),
            Self::field(job, "ended"),
        )
    }

    fn field(job: &Value, name: &str) -> String {
        job.get(name)
            .filter(|value| !value.is_null())
            .map_or_else(|| String::from(Self::EMPTY_TIME), Self::plain)
    }

    fn plain(value: &Value) -> String {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    }

    fn stop_line(record: &Value) -> String {
        format!(
            "Stop sent to job '{}' {}. Its state is now {}; a running job becomes stopped when its process ends.",
            Self::field(record, "job"),
            Self::field(record, "id"),
            Self::field(record, "state"),
        )
    }
}
