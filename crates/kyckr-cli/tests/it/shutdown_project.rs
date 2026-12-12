use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend};
use crate::linked_serve::LinkedServe;
use std::error::Error;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::thread::JoinHandle;
use std::time::Duration;

pub(crate) struct ShutdownProject {
    project: BackendProject,
}

impl ShutdownProject {
    pub(crate) const DEVELOPMENT: &'static [&'static str] = &[];
    pub(crate) const PRODUCTION: &'static [&'static str] = &["--production"];
    pub(crate) const SIGNALS: [&'static str; 2] = ["TERM", "INT"];
    pub(crate) const SLOW_PATH: &'static str = "server/controllers/SlowController.js";
    pub(crate) const SHORT_WAIT_MS: u32 = 3_000;
    pub(crate) const OVER_GRACE_WAIT_MS: u32 = 5_000;
    pub(crate) const GRACE_MS: u32 = 2_000;
    pub(crate) const NO_GRACE_MS: u32 = 0;
    pub(crate) const BROKEN: &'static str = "@RequestRoute(\"/items\")\n@Public\nclass ItemsController {\n  @GetRoute\n  getItems() { return [2, 2] }\n}\n";
    pub(crate) const DUPLICATE: &'static str = "appears 2 times";
    pub(crate) const FOREVER_PATH: &'static str = "server/controllers/ForeverController.py";
    pub(crate) const FOREVER: &'static str = "import time\n\n\n@request_route(\"/forever\")\n@public\nclass ForeverController:\n    @stream_route\n    def stream(self, request):\n        yield from self._ticks()\n\n    def _ticks(self):\n        while True:\n            yield {\"tick\": 1}\n            time.sleep(1)\n";
    pub(crate) const PYTHON: &'static str = "python3";
    pub(crate) const VERSION: &'static str = "--version";
    pub(crate) const ANSWERED: &'static str = "HTTP/1.1 200";
    pub(crate) const UNAVAILABLE: &'static str = "HTTP/1.1 503";
    pub(crate) const LATE: &'static str = "[\"late\"]";
    pub(crate) const EXIT_SECONDS: u64 = 30;
    pub(crate) const STREAM_STOP: Duration = Duration::from_secs(3);
    pub(crate) const OVER_GRACE_STOP: Duration = Duration::from_millis(3_500);
    pub(crate) const NO_GRACE_STOP: Duration = Duration::from_millis(1_800);
    pub(crate) const INPUT_ENDED_STOP: Duration = Duration::from_millis(2_000);
    pub(crate) const CHILD_WAIT: Duration = Duration::from_secs(10);
    const SLOW: &'static str = "@RequestRoute('/slow')\n@Public\nexport class SlowController {\n  static _WAIT_MS = WAIT\n\n  /** @returns {string[]} */\n  @GetRoute\n  getSlow() {\n    return this.#waited()\n  }\n\n  /** @returns {string[]} */\n  #waited() {\n    const end = Date.now() + SlowController._WAIT_MS\n    while (Date.now() < end) {\n      Math.sqrt(end)\n    }\n    return ['late']\n  }\n}\n";
    const WAIT: &'static str = "WAIT";
    const SLOW_ROUTE: &'static str = "/slow";
    const STREAM_ROUTE: &'static str = "/forever";
    const JSON: &'static str = "application/json";
    const EVENTS: &'static str = "text/event-stream";
    const TICK: &'static str = "tick";
    const NO_CONNECTION: &'static str = "no connection";
    const SECRET_HEADER: &'static str = "x-tachyon-backend-secret";
    const ANSWER_WAIT: Duration = Duration::from_secs(30);
    const IN_FLIGHT_SETTLE: Duration = Duration::from_secs(1);
    const READ_BUFFER: usize = 1_024;

    pub(crate) fn with(relative: &str, contents: &str) -> Result<Self, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(relative, contents)?;
        Ok(Self { project })
    }

    pub(crate) fn with_slow(wait_ms: u32) -> Result<Self, Box<dyn Error>> {
        let controller = Self::SLOW.replace(Self::WAIT, &wait_ms.to_string());
        Self::with(Self::SLOW_PATH, &controller)
    }

    pub(crate) fn started(&self, arguments: &[&str]) -> Result<LinkedServe, Box<dyn Error>> {
        LinkedServe::start(self.project.command(arguments))
    }

    pub(crate) fn linked(
        &self,
        arguments: &[&str],
    ) -> Result<(LinkedServe, String, String), Box<dyn Error>> {
        let mut linked = self.started(arguments)?;
        let address = linked.ready_address()?;
        let secret = ControlledBackend::secret(&self.project)?;
        Ok((linked, address, secret))
    }

    pub(crate) fn served(
        &self,
        arguments: &[&str],
    ) -> Result<(RunningBackend, String, String), Box<dyn Error>> {
        let (backend, address) = RunningBackend::ready(self.project.command(arguments))?;
        let secret = ControlledBackend::secret(&self.project)?;
        Ok((backend, address, secret))
    }

    pub(crate) fn slow_answer_in_flight(address: &str, secret: &str) -> JoinHandle<String> {
        let address = address.to_owned();
        let secret = secret.to_owned();
        let answer =
            std::thread::spawn(move || Self::ask(&address, Self::SLOW_ROUTE, &secret, Self::JSON));
        std::thread::sleep(Self::IN_FLIGHT_SETTLE);
        answer
    }

    pub(crate) fn joined(answer: JoinHandle<String>) -> Result<String, Box<dyn Error>> {
        answer
            .join()
            .map_err(|_panic| "the request thread panicked".into())
    }

    pub(crate) fn ask(address: &str, path: &str, secret: &str, accept: &str) -> String {
        let Ok(mut stream) = TcpStream::connect(address) else {
            return String::from(Self::NO_CONNECTION);
        };
        let _timeout = stream.set_read_timeout(Some(Self::ANSWER_WAIT));
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: {accept}\r\n{}: {secret}\r\nConnection: close\r\n\r\n",
            Self::SECRET_HEADER
        );
        let _written = stream.write_all(request.as_bytes());
        let mut answer = String::new();
        let _read = stream.read_to_string(&mut answer);
        answer
    }

    pub(crate) fn open_stream(address: &str, secret: &str) -> Result<TcpStream, Box<dyn Error>> {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Self::ANSWER_WAIT))?;
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: {}\r\n{}: {secret}\r\n\r\n",
            Self::STREAM_ROUTE,
            Self::EVENTS,
            Self::SECRET_HEADER
        );
        stream.write_all(request.as_bytes())?;
        Self::first_tick(&mut stream)?;
        Ok(stream)
    }

    fn first_tick(stream: &mut TcpStream) -> Result<(), Box<dyn Error>> {
        let mut seen = String::new();
        let mut buffer = vec![0_u8; Self::READ_BUFFER];
        while !seen.contains(Self::TICK) {
            let read = stream.read(&mut buffer)?;
            if read == 0 {
                return Err(format!("the stream closed before its first tick: {seen}").into());
            }
            seen.push_str(&String::from_utf8_lossy(
                buffer.get(..read).unwrap_or_default(),
            ));
        }
        Ok(())
    }
}
