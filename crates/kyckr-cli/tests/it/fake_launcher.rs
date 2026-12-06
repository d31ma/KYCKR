use std::error::Error;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{ChildStdin, ChildStdout};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;
use yckr_contracts::{
    LauncherIdentity, LauncherLine, LauncherMessage, LauncherName, LauncherReady, LauncherRequest,
    LauncherShutdown, ProductEvent,
};

pub(crate) struct FakeLauncher;

impl FakeLauncher {
    pub(crate) const TOKEN: &'static str = "fixture_token_not_a_secret_0000000000000000";
    pub(crate) const PIPES: &'static str = "stdio";

    pub(crate) fn attach(
        mut stdin: ChildStdin,
        stdout: ChildStdout,
    ) -> Result<LauncherConnection, Box<dyn Error>> {
        writeln!(stdin, "{}", Self::TOKEN)?;
        Ok(LauncherConnection::new(stdin, stdout))
    }
}

pub(crate) struct LauncherConnection {
    writer: Option<ChildStdin>,
    lines: Option<Receiver<String>>,
    seen: Vec<String>,
    stray: Vec<String>,
}

impl LauncherConnection {
    const WAIT_SECONDS: u64 = 120;
    const KIND: &'static str = "kind";

    fn new(stdin: ChildStdin, stdout: ChildStdout) -> Self {
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Self {
            writer: Some(stdin),
            lines: Some(lines),
            seen: Vec::new(),
            stray: Vec::new(),
        }
    }

    pub(crate) fn receive(&mut self) -> Result<LauncherMessage, Box<dyn Error>> {
        loop {
            let line = self.next_line()?;
            if Self::is_protocol(&line) {
                return LauncherLine::decode(&line).map_err(|failure| failure.message.into());
            }
            self.stray.push(line);
        }
    }

    fn next_line(&mut self) -> Result<String, Box<dyn Error>> {
        let lines = self.lines.as_ref().ok_or("the launcher stopped reading")?;
        let line = match lines.recv_timeout(Duration::from_secs(Self::WAIT_SECONDS)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => return Err("no line within the wait".into()),
            Err(RecvTimeoutError::Disconnected) => {
                return Err("the product closed its standard output".into());
            }
        };
        self.seen.push(line.clone());
        Ok(line)
    }

    fn is_protocol(line: &str) -> bool {
        serde_json::from_str::<serde_json::Value>(line)
            .ok()
            .is_some_and(|value| value.get(Self::KIND).is_some())
    }

    pub(crate) fn receive_event(&mut self) -> Result<ProductEvent, Box<dyn Error>> {
        let message = self.receive()?;
        let LauncherMessage::Event(event) = message else {
            return Err(format!("expected an event, got {message:?}").into());
        };
        Ok(event)
    }

    pub(crate) fn send(&mut self, message: &LauncherMessage) -> Result<(), Box<dyn Error>> {
        let line = LauncherLine::encode(message).map_err(|failure| failure.message)?;
        self.send_text(&line)
    }

    pub(crate) fn send_text(&mut self, line: &str) -> Result<(), Box<dyn Error>> {
        let writer = self.writer.as_mut().ok_or("standard input is closed")?;
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        Ok(())
    }

    pub(crate) fn ready(&mut self) -> Result<(), Box<dyn Error>> {
        self.send(&LauncherMessage::Ready(LauncherReady {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            launcher: LauncherIdentity {
                name: LauncherName::Yckr,
                version: String::from(yckr_contracts::PRODUCT_VERSION),
            },
        }))
    }

    pub(crate) fn request(&mut self, id: &str, operation: &str) -> Result<(), Box<dyn Error>> {
        let mut request = LauncherRequest::status(LauncherLine::PROTOCOL_VERSION, id);
        operation.clone_into(&mut request.operation);
        self.send(&LauncherMessage::Request(request))
    }

    pub(crate) fn shutdown(&mut self, grace_ms: u32) -> Result<(), Box<dyn Error>> {
        self.send(&LauncherMessage::Shutdown(LauncherShutdown {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            grace_ms,
        }))
    }

    pub(crate) fn close(&mut self) {
        self.writer = None;
    }

    pub(crate) fn go_away(&mut self) {
        self.writer = None;
        self.lines = None;
    }

    pub(crate) fn all_lines(&mut self) -> Vec<String> {
        let waiting: Vec<String> = self
            .lines
            .as_ref()
            .map(|lines| lines.try_iter().collect())
            .unwrap_or_default();
        self.seen.extend(waiting);
        self.seen.clone()
    }

    pub(crate) fn stray_lines(&self) -> Vec<String> {
        self.stray.clone()
    }
}
