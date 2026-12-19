#![allow(clippy::expect_used)]

use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::store_timing::{RunningServer, TimedProject};
use std::io::{BufRead as _, BufReader, Read as _};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ProcessController {
    path: &'static str,
    source: &'static str,
    program: &'static str,
}

impl ProcessController {
    const PYTHON: Self = Self {
        path: "server/controllers/ProcessController.py",
        source: "import os\nimport time\n\n\n@request_route(\"/process\")\n@public\nclass ProcessController:\n    @get_route\n    def get_process(self) -> int:\n        return os.getpid()\n\n    @get_route(\"/forever\")\n    def get_forever(self) -> int:\n        return self._wait()\n\n    def _wait(self) -> int:\n        while True:\n            time.sleep(1)\n",
        program: HandlerToolchain::PYTHON,
    };
    const PYTHON_SOCKET: Self = Self {
        path: "server/controllers/ProcessController.py",
        source: "import os\nfrom models import Note\n\n\n@socket_route(\"/process\")\n@public\nclass ProcessController:\n    @on_open\n    def on_open(self, session):\n        session.send(os.getpid())\n\n    @on_message\n    def on_message(self, session, message: Note):\n        session.send(message)\n",
        program: HandlerToolchain::PYTHON,
    };
    const JAVASCRIPT: Self = Self {
        path: "server/controllers/ProcessController.js",
        source: "@RequestRoute('/process')\n@Public\nexport class ProcessController {\n  /** @returns {number} */\n  @GetRoute\n  getProcess() {\n    return process.pid\n  }\n}\n",
        program: "node",
    };
    const RUBY: Self = Self {
        path: "server/controllers/ProcessController.rb",
        source: "#[RequestRoute(\"/process\")]\n#[Public]\nclass ProcessController\n  # @return [Integer]\n  #[GetRoute]\n  def get_process\n    Process.pid\n  end\nend\n",
        program: "ruby",
    };
    const PHP: Self = Self {
        path: "server/controllers/ProcessController.php",
        source: "<?php\n#[RequestRoute(\"/process\")]\n#[Public]\nclass ProcessController {\n    #[GetRoute]\n    public function getProcess(): int {\n        return getmypid();\n    }\n}\n",
        program: "php-cgi",
    };
    const ALL: [Self; 4] = [Self::PYTHON, Self::JAVASCRIPT, Self::RUBY, Self::PHP];
    const MODEL_PATH: &'static str = "server/models/Note.py";
    const MODEL: &'static str =
        "from dataclasses import dataclass\n\n\n@dataclass\nclass Note:\n    text: str\n";
    const ROUTE: &'static str = "/process";
    const FOREVER_ROUTE: &'static str = "/process/forever";
    const HEAD_END: &'static str = "\r\n\r\n";
    const VERSION: &'static str = "--version";
    const IN_FLIGHT_SETTLE: Duration = Duration::from_secs(1);
    const EXIT_LIMIT: Duration = Duration::from_secs(10);
    const POLL: Duration = Duration::from_millis(100);

    fn available(self) -> bool {
        HandlerToolchain::checked(self.program, Self::VERSION)
    }

    fn served(self) -> (TimedProject, RunningServer) {
        let project = TimedProject::without_controllers();
        let server = self.served_in(&project);
        (project, server)
    }

    fn served_in(self, project: &TimedProject) -> RunningServer {
        project.write(self.path, self.source);
        project.start(None)
    }

    fn handler_pid(server: &RunningServer) -> u32 {
        let answer = server.get(Self::ROUTE);
        answer
            .lines()
            .last()
            .and_then(|body| body.trim().parse().ok())
            .unwrap_or_else(|| panic!("the handler did not answer its process id: {answer}"))
    }

    fn socket_pid(stream: TcpStream) -> u32 {
        let mut reader = BufReader::new(stream);
        let mut head = String::new();
        while !head.ends_with(Self::HEAD_END) {
            let read = reader.read_line(&mut head).expect("socket answer");
            assert!(read > 0, "the socket did not open: {head}");
        }
        let mut frame_head = [0_u8; 2];
        reader.read_exact(&mut frame_head).expect("frame head");
        let mut message = vec![0_u8; usize::from(frame_head[1])];
        reader.read_exact(&mut message).expect("frame");
        let text = String::from_utf8_lossy(&message).into_owned();
        text.parse()
            .unwrap_or_else(|_| panic!("the socket did not send its process id: {text}"))
    }

    fn kill(server: &mut RunningServer) {
        server.child.kill().expect("kill kyckr serve");
        server.child.wait().expect("reap kyckr serve");
    }

    fn assert_exits(pid: u32) {
        let started = Instant::now();
        while Self::running(pid) && started.elapsed() < Self::EXIT_LIMIT {
            std::thread::sleep(Self::POLL);
        }
        let left = Self::running(pid);
        Self::end(pid, left);
        assert!(!left, "handler {pid} outlived its server");
    }

    fn end(pid: u32, left: bool) {
        if left {
            Self::end_process(pid);
        }
    }

    #[cfg(unix)]
    fn running(pid: u32) -> bool {
        !crate::process_tree::ProcessTree::running(&[pid])
            .expect("process list")
            .is_empty()
    }

    #[cfg(windows)]
    fn running(pid: u32) -> bool {
        !crate::windows_serve::WindowsServe::still_running(&[pid.to_string()])
            .expect("process list")
            .is_empty()
    }

    #[cfg(unix)]
    fn end_process(pid: u32) {
        let _sent = std::process::Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }

    #[cfg(windows)]
    fn end_process(pid: u32) {
        let _sent = std::process::Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .status();
    }
}

fn exits_with_its_server(controller: ProcessController) {
    if !controller.available() {
        return;
    }
    let (_project, mut server) = controller.served();
    let pid = ProcessController::handler_pid(&server);
    assert!(ProcessController::running(pid), "handler {pid} stays warm");
    ProcessController::kill(&mut server);
    ProcessController::assert_exits(pid);
}

one_test_per_case!(
    an_idle_handler_exits_when_its_server_is_killed,
    exits_with_its_server,
    all ProcessController::ALL,
    [
        in_python => ProcessController::PYTHON,
        in_javascript => ProcessController::JAVASCRIPT,
        in_ruby => ProcessController::RUBY,
        in_php => ProcessController::PHP,
    ]
);

#[test]
fn a_python_handler_in_an_endless_call_exits_when_its_server_is_killed() {
    if !ProcessController::PYTHON.available() {
        return;
    }
    let (_project, mut server) = ProcessController::PYTHON.served();
    let pid = ProcessController::handler_pid(&server);
    let _call = server.ask(ProcessController::FOREVER_ROUTE);
    std::thread::sleep(ProcessController::IN_FLIGHT_SETTLE);
    ProcessController::kill(&mut server);
    ProcessController::assert_exits(pid);
}

#[test]
fn a_python_socket_handler_exits_when_its_server_is_killed() {
    if !ProcessController::PYTHON_SOCKET.available() {
        return;
    }
    let project = TimedProject::without_controllers();
    project.write(ProcessController::MODEL_PATH, ProcessController::MODEL);
    let mut server = ProcessController::PYTHON_SOCKET.served_in(&project);
    let socket = server.open_socket(ProcessController::ROUTE);
    let kept_open = socket.try_clone().expect("socket");
    let pid = ProcessController::socket_pid(socket);
    ProcessController::kill(&mut server);
    ProcessController::assert_exits(pid);
    drop(kept_open);
}
