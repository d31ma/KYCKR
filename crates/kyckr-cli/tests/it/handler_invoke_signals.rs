use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

struct SlowHandler {
    controller: &'static str,
    source: &'static str,
}

struct Ended {
    status: ExitStatus,
    stderr: String,
    _project: tempfile::TempDir,
    handlers: Vec<u32>,
}

impl SlowHandler {
    const JAVASCRIPT: Self = Self {
        controller: "server/controllers/SlowController.js",
        source: "import { writeFileSync } from 'node:fs'\n\n@RequestRoute(\"/slow\")\n@Public\nclass SlowController {\n  static _WAIT_MS = 30000\n\n  @GetRoute\n  getSlow() {\n    return this.#waited()\n  }\n\n  #waited() {\n    writeFileSync('HANDLER_REACHED_FILE', '')\n    const end = Date.now() + SlowController._WAIT_MS\n    while (Date.now() < end) {\n      Math.sqrt(end)\n    }\n    return ['late']\n  }\n}\n",
    };
    const PYTHON: Self = Self {
        controller: "server/controllers/SlowController.py",
        source: "import time\n\n\n@request_route(\"/slow\")\n@public\nclass SlowController:\n    @get_route\n    def get_slow(self):\n        open(\"HANDLER_REACHED_FILE\", \"w\").close()\n        time.sleep(30)\n        return ['late']\n",
    };
    const PYTHON_LOADING: Self = Self {
        controller: "server/controllers/SlowController.py",
        source: "import time\n\n\n@request_route(\"/slow\")\n@public\nclass SlowController:\n    _REACHED = open(\"HANDLER_REACHED_FILE\", \"w\").close()\n    _LOADED = time.sleep(30)\n\n    @get_route\n    def get_slow(self):\n        return ['late']\n",
    };
    const PYTHON_SELF_INTERRUPT: Self = Self {
        controller: "server/controllers/SlowController.py",
        source: "import os\nimport signal\nimport time\n\n\n@request_route(\"/slow\")\n@public\nclass SlowController:\n    @get_route\n    def get_slow(self):\n        os.kill(os.getpid(), signal.SIGINT)\n        time.sleep(30)\n        return ['late']\n",
    };
    const PYTHON_SELF_TERMINATE: Self = Self {
        controller: "server/controllers/SlowController.py",
        source: "import os\nimport signal\nimport time\n\n\n@request_route(\"/slow\")\n@public\nclass SlowController:\n    @get_route\n    def get_slow(self):\n        os.kill(os.getpid(), signal.SIGTERM)\n        time.sleep(30)\n        return ['late']\n",
    };
    const PYTHON_EXIT_THREE: Self = Self {
        controller: "server/controllers/SlowController.py",
        source: "import os\n\n\n@request_route(\"/slow\")\n@public\nclass SlowController:\n    @get_route\n    def get_slow(self):\n        os._exit(3)\n",
    };
    const RUBY: Self = Self {
        controller: "server/controllers/SlowController.rb",
        source: "#[RequestRoute(\"/slow\")]\n#[Public]\nclass SlowController\n  #[GetRoute]\n  def get_slow\n    File.write(\"HANDLER_REACHED_FILE\", \"\")\n    sleep 30\n    [\"late\"]\n  end\nend\n",
    };
    const RUBY_LOADING: Self = Self {
        controller: "server/controllers/SlowController.rb",
        source: "#[RequestRoute(\"/slow\")]\n#[Public]\nclass SlowController\n  REACHED = File.write(\"HANDLER_REACHED_FILE\", \"\")\n  LOADED = sleep(30)\n\n  #[GetRoute]\n  def get_slow\n    [\"late\"]\n  end\nend\n",
    };
    const REACHED_MARK: &'static str = "HANDLER_REACHED_FILE";
    const REACHED_FILE: &'static str = "handler-reached";
    const POLL: Duration = Duration::from_millis(20);
    const BOUND: Duration = Duration::from_mins(1);
    const CANCELLED: &'static str = "KY2111";
    const TERMINATED: &'static str = "KY2115";
    const CRASHED: &'static str = "KY2104";
    const LOAD_FAILED: &'static str = "KY2201";

    fn project(&self) -> Result<tempfile::TempDir, Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let path = root.path().join(self.controller);
        fs::create_dir_all(path.parent().ok_or("controller folder")?)?;
        let reached = root.path().join(Self::REACHED_FILE);
        let source = self
            .source
            .replace(Self::REACHED_MARK, &reached.to_string_lossy());
        fs::write(path, source)?;
        Ok(root)
    }

    fn invoked(&self, project: &Path) -> Result<Child, Box<dyn Error>> {
        Ok(Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["handler", "invoke", self.controller, "--route", "/slow"])
            .arg("--project")
            .arg(project)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?)
    }

    fn signalled(&self, signal: &str) -> Result<Ended, Box<dyn Error>> {
        let project = self.project()?;
        let mut child = self.invoked(project.path())?;
        let handler = Self::reached_handler(&mut child, project.path())?;
        Self::send(signal, child.id())?;
        Self::ended(&mut child, project, vec![handler])
    }

    fn child_signalled(&self, signal: &str) -> Result<Ended, Box<dyn Error>> {
        let project = self.project()?;
        let mut child = self.invoked(project.path())?;
        let handler = Self::reached_handler(&mut child, project.path())?;
        Self::send(signal, handler)?;
        Self::ended(&mut child, project, vec![handler])
    }

    fn reached_handler(child: &mut Child, project: &Path) -> Result<u32, Box<dyn Error>> {
        Self::wait_for_the_handler(child, &project.join(Self::REACHED_FILE))?;
        let handlers = Self::children_of(child.id())?;
        assert_eq!(
            handlers.len(),
            1,
            "one handler process expected: {handlers:?}"
        );
        Ok(handlers.first().copied().ok_or("no handler process")?)
    }

    fn wait_for_the_handler(child: &mut Child, reached: &Path) -> Result<(), Box<dyn Error>> {
        let deadline = Instant::now() + Self::BOUND;
        while !reached.exists() && child.try_wait()?.is_none() && Instant::now() < deadline {
            std::thread::sleep(Self::POLL);
        }
        if reached.exists() {
            return Ok(());
        }
        child.kill()?;
        child.wait()?;
        let stderr = Self::stderr_of(child)?;
        Err(format!("the handler was not reached: {stderr}").into())
    }

    fn unsignalled(&self) -> Result<Ended, Box<dyn Error>> {
        let project = self.project()?;
        let mut child = self.invoked(project.path())?;
        let handlers = Self::children_while_running(&mut child)?;
        Self::ended(&mut child, project, handlers)
    }

    fn send(signal: &str, pid: u32) -> Result<(), Box<dyn Error>> {
        let sent = Command::new("/bin/kill")
            .args([format!("-{signal}"), pid.to_string()])
            .status()?;
        assert!(sent.success(), "kill -{signal} {pid}");
        Ok(())
    }

    fn ended(
        child: &mut Child,
        project: tempfile::TempDir,
        handlers: Vec<u32>,
    ) -> Result<Ended, Box<dyn Error>> {
        let status = Self::exited(child)?;
        let stderr = Self::stderr_of(child)?;
        Ok(Ended {
            status,
            stderr,
            _project: project,
            handlers,
        })
    }

    fn stderr_of(child: &mut Child) -> Result<String, Box<dyn Error>> {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            std::io::Read::read_to_string(&mut pipe, &mut stderr)?;
        }
        Ok(stderr)
    }

    fn exited(child: &mut Child) -> Result<ExitStatus, Box<dyn Error>> {
        let deadline = Instant::now() + Self::BOUND;
        let mut status = child.try_wait()?;
        while status.is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            status = child.try_wait()?;
        }
        Ok(status.ok_or("kyckr handler invoke did not exit within 60 s")?)
    }

    fn table() -> Result<Vec<(u32, u32)>, Box<dyn Error>> {
        let listing = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid="])
            .output()?;
        Ok(String::from_utf8_lossy(&listing.stdout)
            .lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
            })
            .collect())
    }

    fn children_of(parent: u32) -> Result<Vec<u32>, Box<dyn Error>> {
        Ok(Self::table()?
            .into_iter()
            .filter(|(_, ppid)| *ppid == parent)
            .map(|(pid, _)| pid)
            .collect())
    }

    fn children_while_running(child: &mut Child) -> Result<Vec<u32>, Box<dyn Error>> {
        let deadline = Instant::now() + Self::BOUND;
        let mut seen = Vec::new();
        while child.try_wait()?.is_none() && Instant::now() < deadline {
            for pid in Self::children_of(child.id())? {
                if !seen.contains(&pid) {
                    seen.push(pid);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(seen)
    }

    fn alive(pids: &[u32]) -> Result<Vec<u32>, Box<dyn Error>> {
        let running: Vec<u32> = Self::table()?.into_iter().map(|(pid, _)| pid).collect();
        Ok(pids
            .iter()
            .copied()
            .filter(|pid| running.contains(pid))
            .collect())
    }

    fn nothing_left(ended: &Ended) -> Result<(), Box<dyn Error>> {
        assert_eq!(
            Self::alive(&ended.handlers)?,
            Vec::<u32>::new(),
            "a handler process is left"
        );
        std::thread::sleep(Duration::from_secs(5));
        assert_eq!(
            Self::alive(&ended.handlers)?,
            Vec::<u32>::new(),
            "a handler process is left 5 s later"
        );
        Ok(())
    }

    fn assert_cancelled(ended: &Ended) -> Result<(), Box<dyn Error>> {
        assert_eq!(ended.status.code(), Some(1), "{}", ended.stderr);
        assert!(ended.stderr.contains(Self::CANCELLED), "{}", ended.stderr);
        assert!(!ended.stderr.contains(Self::CRASHED), "{}", ended.stderr);
        assert!(
            !ended.stderr.contains(Self::LOAD_FAILED),
            "{}",
            ended.stderr
        );
        Self::nothing_left(ended)
    }

    fn assert_terminated(ended: &Ended) -> Result<(), Box<dyn Error>> {
        assert_eq!(ended.status.code(), Some(143), "{}", ended.stderr);
        assert!(!ended.stderr.contains(Self::CANCELLED), "{}", ended.stderr);
        assert!(!ended.stderr.contains(Self::TERMINATED), "{}", ended.stderr);
        Self::nothing_left(ended)
    }
}

#[test]
fn an_interrupt_cancels_the_invocation_with_the_cancel_failure() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_cancelled(&SlowHandler::JAVASCRIPT.signalled("INT")?)
}

#[test]
fn a_terminate_request_cancels_the_invocation_and_exits_with_143() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_terminated(&SlowHandler::JAVASCRIPT.signalled("TERM")?)
}

#[test]
fn a_javascript_handler_ended_by_sigint_reads_as_cancelled() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_cancelled(&SlowHandler::JAVASCRIPT.child_signalled("INT")?)
}

#[test]
fn a_javascript_handler_ended_by_sigterm_exits_with_143() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_terminated(&SlowHandler::JAVASCRIPT.child_signalled("TERM")?)
}

#[test]
fn a_python_handler_ended_by_sigint_during_the_call_reads_as_cancelled()
-> Result<(), Box<dyn Error>> {
    SlowHandler::assert_cancelled(&SlowHandler::PYTHON.child_signalled("INT")?)
}

#[test]
fn a_python_handler_ended_by_sigint_while_it_loads_reads_as_cancelled() -> Result<(), Box<dyn Error>>
{
    SlowHandler::assert_cancelled(&SlowHandler::PYTHON_LOADING.child_signalled("INT")?)
}

#[test]
fn a_python_handler_ended_by_sigterm_exits_with_143() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_terminated(&SlowHandler::PYTHON.child_signalled("TERM")?)
}

#[test]
fn a_ruby_handler_ended_by_sigint_during_the_call_reads_as_cancelled() -> Result<(), Box<dyn Error>>
{
    SlowHandler::assert_cancelled(&SlowHandler::RUBY.child_signalled("INT")?)
}

#[test]
fn a_ruby_handler_ended_by_sigint_while_it_loads_reads_as_cancelled() -> Result<(), Box<dyn Error>>
{
    SlowHandler::assert_cancelled(&SlowHandler::RUBY_LOADING.child_signalled("INT")?)
}

#[test]
fn a_ruby_handler_ended_by_sigterm_while_it_loads_exits_with_143() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_terminated(&SlowHandler::RUBY_LOADING.child_signalled("TERM")?)
}

#[test]
fn a_handler_that_interrupts_itself_reads_as_cancelled() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_cancelled(&SlowHandler::PYTHON_SELF_INTERRUPT.unsignalled()?)
}

#[test]
fn a_handler_that_terminates_itself_exits_with_143() -> Result<(), Box<dyn Error>> {
    SlowHandler::assert_terminated(&SlowHandler::PYTHON_SELF_TERMINATE.unsignalled()?)
}

#[test]
fn a_handler_that_exits_with_code_three_still_reads_as_a_crash() -> Result<(), Box<dyn Error>> {
    let ended = SlowHandler::PYTHON_EXIT_THREE.unsignalled()?;
    assert_eq!(ended.status.code(), Some(1), "{}", ended.stderr);
    assert!(
        ended.stderr.contains(SlowHandler::CRASHED),
        "{}",
        ended.stderr
    );
    SlowHandler::nothing_left(&ended)
}
