use kyckr::{Failure, KyckrCode};
use std::io;
use std::path::Path;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_cli::{CliFailure, ProjectRoot};
use yckr_serve::backend_record::BackendRecord;
use yckr_serve::backend_secret::BackendSecret;
use yckr_serve::rendezvous_folder::RendezvousFolder;

pub struct JobsCall {
    address: String,
    secret: BackendSecret,
}

impl JobsCall {
    const REFUSED: u16 = 1302;
    const HEAD_END: &'static str = "\r\n\r\n";
    const START_HELP: &'static str = "Start the backend first with yckr --k serve <root>, then run this command again with the same root.";
    const CALL_HELP: &'static str = "Check that the backend still runs; its rendezvous file may be left from a backend that stopped.";
    const SERVER_HELP: &'static str = "See docs/JOBS.md for the job list and stop rules.";

    pub fn connect(project: &Path) -> Result<Self, Failure> {
        let root = ProjectRoot::resolve(project)?;
        let record = Self::record(&root)?;
        Ok(Self {
            address: record.address.clone(),
            secret: record.secret(),
        })
    }

    pub async fn get(&self, path: &str) -> Result<String, Failure> {
        let request = self.request("GET", path, "");
        self.exchange(&request).await
    }

    pub async fn post(&self, path: &str, body: &str) -> Result<String, Failure> {
        let request = self.request("POST", path, body);
        self.exchange(&request).await
    }

    fn record(root: &Path) -> Result<BackendRecord, Failure> {
        let folder =
            RendezvousFolder::for_project(root).map_err(|error| Self::call_failure(&error))?;
        let record = BackendRecord::read(&folder).map_err(|error| Self::call_failure(&error))?;
        record.ok_or_else(|| Self::no_backend(root))
    }

    fn request(&self, method: &str, path: &str, body: &str) -> String {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\n{}: {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.address,
            BackendSecret::HEADER,
            self.secret.text(),
            body.len()
        )
    }

    async fn exchange(&self, request: &str) -> Result<String, Failure> {
        let answer = self
            .send(request)
            .await
            .map_err(|error| Self::call_failure(&error))?;
        Self::body_of_success(&answer)
    }

    async fn send(&self, request: &str) -> io::Result<String> {
        let mut stream = TcpStream::connect(&self.address).await?;
        stream.write_all(request.as_bytes()).await?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await?;
        Ok(String::from_utf8_lossy(&answer).into_owned())
    }

    fn body_of_success(answer: &str) -> Result<String, Failure> {
        let (head, body) = answer.split_once(Self::HEAD_END).unwrap_or((answer, ""));
        let success = head
            .split(' ')
            .nth(1)
            .is_some_and(|status| status.starts_with('2'));
        success
            .then(|| body.to_owned())
            .ok_or_else(|| Self::server_failure(head, body))
    }

    fn no_backend(root: &Path) -> Failure {
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!("No kyckr backend runs for {}.", root.display()),
            Self::START_HELP,
        )
    }

    fn call_failure(error: &io::Error) -> Failure {
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!("The running backend cannot be reached: {error}"),
            Self::CALL_HELP,
        )
    }

    fn server_failure(head: &str, body: &str) -> Failure {
        let status = head.lines().next().unwrap_or_default();
        CliFailure::coded(
            KyckrCode::from_number(Self::REFUSED),
            format!("The backend refused the call ({status}): {}", body.trim()),
            Self::SERVER_HELP,
        )
    }
}
