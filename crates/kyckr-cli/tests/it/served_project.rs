use crate::backend_support::{BackendProject, RunningBackend};
use crate::windows_egress::WindowsEgress;
use std::error::Error;
use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub(crate) struct ProbeProject {
    project: BackendProject,
}

impl ProbeProject {
    pub(crate) const SECRET_HEADER: &'static str = "x-yckr-backend-secret";
    pub(crate) const OK: &'static str = "HTTP/1.1 200 OK";
    const APPLICATION_PATH: &'static str = "server/application.json";
    const APPLICATION: &'static str =
        r#"{"datasource":{"driver":"sqlite","url":"sqlite::memory:"},"cohesion":{"check":false}}"#;
    const CONTROLLER_PATH: &'static str = "server/controllers/ProbeController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/probe')\n@Public\nexport class ProbeController {\n  @GetRoute\n  async get(@FromQuery('target') target) {\n    try {\n      const answer = await fetch(target)\n      return `${answer.status} ${await answer.text()}`\n    } catch (error) {\n      return `failed ${error} ${error.cause?.message ?? ''}`\n    }\n  }\n}\n";
    const ANSWER_SECONDS: u64 = 60;
    const HEAD_END: &'static str = "\r\n\r\n";
    const RECORD_SECRET: &'static str = "secret";
    const STILL_RUNNING: &'static str = "kyckr is still running";
    const HEADER_SEPARATOR: &'static str = ": ";
    const LINE_END: &'static str = "\r\n";
    pub(crate) const EXIT_ONE: &'static str = "exit status: 1";

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        Self::server_only(&[
            (Self::APPLICATION_PATH, Self::APPLICATION),
            (Self::CONTROLLER_PATH, Self::CONTROLLER),
        ])
    }

    pub(crate) fn server_only(files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let project = BackendProject::new()?;
        std::fs::remove_file(project.root()?.join(BackendProject::CONTROLLER_PATH))?;
        for (relative, contents) in files {
            project.write(relative, contents)?;
        }
        Ok(Self { project })
    }

    pub(crate) fn root(&self) -> Result<PathBuf, Box<dyn Error>> {
        self.project.root()
    }

    pub(crate) fn plain_command(&self, arguments: &[&str]) -> Command {
        self.project.command(arguments)
    }

    pub(crate) fn command(&self, arguments: &[&str]) -> Command {
        let mut command = self.project.command(arguments);
        let proxied = self
            .root()
            .and_then(|root| WindowsEgress::proxied_where_unconfinable(&mut command, &root));
        let _ = proxied.is_ok();
        command
    }

    pub(crate) fn ready(
        &self,
        arguments: &[&str],
    ) -> Result<(RunningBackend, u16), Box<dyn Error>> {
        Ok(Self::port_or_refusal(self.command(arguments))??)
    }

    pub(crate) fn refusal(command: Command) -> Result<String, Box<dyn Error>> {
        let Err(refusal) = Self::port_or_refusal(command)? else {
            return Err("kyckr serve got ready instead of refusing".into());
        };
        Ok(refusal)
    }

    pub(crate) fn port_or_refusal(
        command: Command,
    ) -> Result<Result<(RunningBackend, u16), String>, Box<dyn Error>> {
        let mut backend = RunningBackend::start(command)?;
        let limit = Duration::from_secs(RunningBackend::READY_SECONDS);
        let Ok(line) = backend.wait_for(RunningBackend::READY, limit) else {
            return Ok(Err(Self::stopped_with(&mut backend)?));
        };
        let port = Self::port_in(&line)?;
        Ok(Ok((backend, port)))
    }

    fn stopped_with(backend: &mut RunningBackend) -> Result<String, Box<dyn Error>> {
        let status = backend.exited()?.map_or_else(
            || Self::STILL_RUNNING.to_owned(),
            |status| status.to_string(),
        );
        let lines = backend.all_lines();
        Ok(format!("{status}\n{}", lines.join("\n")))
    }

    fn port_in(line: &str) -> Result<u16, Box<dyn Error>> {
        let port = line
            .split(RunningBackend::READY)
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .and_then(|address| address.rsplit(':').next())
            .ok_or("the ready line has no address")?;
        Ok(port.trim().parse::<u16>()?)
    }

    pub(crate) fn get(
        &self,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<String, Box<dyn Error>> {
        self.exchange("GET", port, path, headers)
    }

    pub(crate) fn post(
        &self,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<String, Box<dyn Error>> {
        self.exchange("POST", port, path, headers)
    }

    fn exchange(
        &self,
        method: &str,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<String, Box<dyn Error>> {
        let secret = self.secret()?;
        let extra = headers
            .iter()
            .map(|(name, value)| [*name, Self::HEADER_SEPARATOR, *value, Self::LINE_END].concat())
            .collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\n{}: {secret}\r\n{extra}Connection: close\r\n\r\n",
            Self::SECRET_HEADER
        );
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        stream.set_read_timeout(Some(Duration::from_secs(Self::ANSWER_SECONDS)))?;
        stream.write_all(request.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }

    pub(crate) fn status_and_body(answer: &str) -> Result<(String, String), Box<dyn Error>> {
        let (head, body) = answer
            .split_once(Self::HEAD_END)
            .ok_or_else(|| format!("not an HTTP answer: {answer}"))?;
        let status = head.lines().next().unwrap_or_default().to_owned();
        Ok((status, body.to_owned()))
    }

    pub(crate) fn tool_command(&self, arguments: &[&str]) -> Command {
        self.project.tool_command(arguments)
    }

    pub(crate) fn secret(&self) -> Result<String, Box<dyn Error>> {
        let record = self.project.only_record()?;
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(record)?)?;
        let secret = value[Self::RECORD_SECRET]
            .as_str()
            .ok_or("the rendezvous record has no secret")?;
        Ok(secret.to_owned())
    }
}
