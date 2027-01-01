use kyckr_files::KyckrCode;
use std::io;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic};

pub struct JobFailure;

impl JobFailure {
    pub const TAKEN: u16 = 2231;
    pub const FOLDER: u16 = 2232;
    pub const CHANGE: u16 = 2233;
    pub const FULL: u16 = 2234;
    pub const UNKNOWN: u16 = 2235;
    pub const OFF: u16 = 2236;
    pub const NO_OWNER: u16 = 2240;

    #[must_use]
    pub fn taken(folder: &Path) -> Failure {
        Self::build(
            Self::TAKEN,
            format!(
                "The job folder {} is used by another server.",
                folder.display()
            ),
            "Give each server its own handlers.jobs.folder, or stop the other server.",
        )
    }

    #[must_use]
    pub fn folder(path: &Path, error: &io::Error) -> Failure {
        Self::build(
            Self::FOLDER,
            format!("The job folder {} cannot be used: {error}.", path.display()),
            "Check that the folder exists, is a folder and can be written.",
        )
    }

    #[must_use]
    pub fn not_locked(folder: &Path, error: &io::Error) -> Failure {
        Self::build(
            Self::FOLDER,
            format!(
                "The job folder {} cannot be locked: {error}.",
                folder.display()
            ),
            "Put the project on a disk that supports file locks.",
        )
    }

    #[must_use]
    pub fn change(id: &str, from: &str, to: &str) -> Failure {
        Self::build(
            Self::CHANGE,
            format!("The job {id} cannot change from {from} to {to}."),
            "Change a job only to a state that may follow its current state.",
        )
    }

    #[must_use]
    pub fn full(job: &str) -> Failure {
        Self::build(
            Self::FULL,
            format!("The job {job} has the most waiting jobs its @Job marker allows."),
            "Try again later, or raise mostwaiting in the @Job marker.",
        )
    }

    #[must_use]
    pub fn unknown(id: &str) -> Failure {
        Self::build(
            Self::UNKNOWN,
            format!("There is no job with the id {id}."),
            "Use an id from the job list.",
        )
    }

    #[must_use]
    pub fn off(job: &str) -> Failure {
        Self::build(
            Self::OFF,
            format!(
                "The job {job} was not started: jobs are off on this server (server.workers is false)."
            ),
            "Turn server.workers on to run jobs. Nothing was started.",
        )
    }

    #[must_use]
    pub fn no_owner() -> Failure {
        Self::build(
            Self::NO_OWNER,
            String::from(
                "The job was not started: the identity of the caller has no id and no user.",
            ),
            "Return an id or a user from the identity class, so that the job belongs to a person.",
        )
    }

    #[must_use]
    pub fn is_full(failure: &Failure) -> bool {
        let full = KyckrCode::from_number(Self::FULL);
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == full)
    }

    fn build(code: u16, message: String, help: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(code),
            message,
            Some(help.to_owned()),
            None,
        ))
    }
}
