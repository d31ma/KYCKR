#![allow(clippy::expect_used)]

use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::process_tree::ProcessTree;
use crate::starting_handler::StartingHandler;
use crate::store_timing::{RunningServer, TimedProject};
use std::io::Read as _;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ScriptController {
    path: &'static str,
    source: &'static str,
    program: &'static str,
    version: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ScriptCase {
    controller: ScriptController,
    mode: &'static str,
}

impl ScriptController {
    const JAVASCRIPT: Self = Self {
        path: "server/controllers/WorkController.js",
        source: "@RequestRoute('/work')\n@Public\nexport class WorkController {\n  /** @returns {Promise<string>} */\n  @GetRoute('/forever')\n  async getForever() {\n    while (true) {\n      await new Promise((resolve) => setTimeout(resolve, 1000))\n    }\n  }\n\n  /** @returns {Promise<string>} */\n  @GetRoute('/slow')\n  async getSlow() {\n    await new Promise((resolve) => setTimeout(resolve, 2000))\n    return 'finished'\n  }\n}\n",
        program: "node",
        version: ScriptCase::VERSION,
    };
    const TYPESCRIPT: Self = Self {
        path: "server/controllers/WorkController.ts",
        source: "@RequestRoute('/work')\n@Public\nexport class WorkController {\n  @GetRoute('/forever')\n  async getForever(): Promise<string> {\n    while (true) {\n      await new Promise((resolve) => setTimeout(resolve, 1000))\n    }\n  }\n\n  @GetRoute('/slow')\n  async getSlow(): Promise<string> {\n    await new Promise((resolve) => setTimeout(resolve, 2000))\n    return 'finished'\n  }\n}\n",
        program: "node",
        version: ScriptCase::VERSION,
    };
    const PYTHON: Self = Self {
        path: "server/controllers/WorkController.py",
        source: "import time\n\n\n@request_route(\"/work\")\n@public\nclass WorkController:\n    @get_route(\"/forever\")\n    def get_forever(self) -> str:\n        while True:\n            time.sleep(1)\n\n    @get_route(\"/slow\")\n    def get_slow(self) -> str:\n        time.sleep(2)\n        return \"finished\"\n",
        program: HandlerToolchain::PYTHON,
        version: ScriptCase::VERSION,
    };
    const RUBY: Self = Self {
        path: "server/controllers/WorkController.rb",
        source: "#[RequestRoute(\"/work\")]\n#[Public]\nclass WorkController\n  # @return [String]\n  #[GetRoute(\"/forever\")]\n  def get_forever\n    loop { sleep 1 }\n  end\n\n  # @return [String]\n  #[GetRoute(\"/slow\")]\n  def get_slow\n    sleep 2\n    \"finished\"\n  end\nend\n",
        program: "ruby",
        version: ScriptCase::VERSION,
    };
    const LUA: Self = Self {
        path: "server/controllers/WorkController.lua",
        source: "-- @RequestRoute(\"/work\")\n-- @Public\n---@class WorkController\nWorkController = {}\n\n---@return string\n-- @GetRoute(\"/forever\")\nfunction WorkController:get_forever()\n  while true do\n    os.execute(\"sleep 1\")\n  end\nend\n\n---@return string\n-- @GetRoute(\"/slow\")\nfunction WorkController:get_slow()\n  os.execute(\"sleep 2\")\n  return \"finished\"\nend\n",
        program: "lua",
        version: "-v",
    };
    const PHP: Self = Self {
        path: "server/controllers/WorkController.php",
        source: "<?php\n#[RequestRoute(\"/work\")]\n#[Public]\nclass WorkController {\n    #[GetRoute(\"/forever\")]\n    public function getForever(): string {\n        while (true) {\n            sleep(1);\n        }\n    }\n\n    #[GetRoute(\"/slow\")]\n    public function getSlow(): string {\n        sleep(2);\n        return \"finished\";\n    }\n}\n",
        program: "php-cgi",
        version: ScriptCase::VERSION,
    };
}

impl ScriptCase {
    const WARM: &'static str = "warm";
    const PROCESS: &'static str = "process";
    const ALL_KILLED: [Self; 12] = [
        Self::warm(ScriptController::JAVASCRIPT),
        Self::process(ScriptController::JAVASCRIPT),
        Self::warm(ScriptController::TYPESCRIPT),
        Self::process(ScriptController::TYPESCRIPT),
        Self::warm(ScriptController::PYTHON),
        Self::process(ScriptController::PYTHON),
        Self::warm(ScriptController::RUBY),
        Self::process(ScriptController::RUBY),
        Self::warm(ScriptController::LUA),
        Self::process(ScriptController::LUA),
        Self::warm(ScriptController::PHP),
        Self::process(ScriptController::PHP),
    ];
    const ALL_PROCESS: [Self; 6] = [
        Self::process(ScriptController::JAVASCRIPT),
        Self::process(ScriptController::TYPESCRIPT),
        Self::process(ScriptController::PYTHON),
        Self::process(ScriptController::RUBY),
        Self::process(ScriptController::LUA),
        Self::process(ScriptController::PHP),
    ];
    const APPLICATION: &'static str = "server/application.json";
    const FOREVER_ROUTE: &'static str = "/work/forever";
    const SLOW_ROUTE: &'static str = "/work/slow";
    const FINISHED: &'static str = "finished";
    const VERSION: &'static str = "--version";
    const IN_FLIGHT_SETTLE: Duration = Duration::from_secs(2);
    const EXIT_LIMIT: Duration = Duration::from_secs(5);

    const fn warm(controller: ScriptController) -> Self {
        Self {
            controller,
            mode: Self::WARM,
        }
    }

    const fn process(controller: ScriptController) -> Self {
        Self {
            controller,
            mode: Self::PROCESS,
        }
    }

    fn available(self) -> bool {
        HandlerToolchain::checked(self.controller.program, self.controller.version)
    }

    fn served(self) -> (TimedProject, RunningServer) {
        let project = TimedProject::without_controllers();
        let application = serde_json::json!({
            "handlers": {"isolation": {"mode": self.mode}},
            "cohesion": {"check": false}
        });
        project.write(Self::APPLICATION, &application.to_string());
        project.write(self.controller.path, self.controller.source);
        let server = project.start(None);
        (project, server)
    }

    fn handlers_of(server: &RunningServer) -> Vec<u32> {
        let mut pids = ProcessTree::with_descendants(server.child.id()).expect("process tree");
        pids.retain(|pid| *pid != server.child.id());
        pids
    }

    fn kill(server: &mut RunningServer) {
        server.child.kill().expect("kill kyckr serve");
        server.child.wait().expect("reap kyckr serve");
    }

    fn end_left(pids: &[u32]) {
        for pid in pids {
            Self::end_process(*pid);
        }
    }

    fn end_process(pid: u32) {
        let _sent = std::process::Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
}

fn a_call_in_flight_ends_with_its_server(case: ScriptCase) {
    if !case.available() {
        return;
    }
    let (_project, mut server) = case.served();
    let _call = server.ask(ScriptCase::FOREVER_ROUTE);
    std::thread::sleep(ScriptCase::IN_FLIGHT_SETTLE);
    let handlers = ScriptCase::handlers_of(&server);
    assert!(!handlers.is_empty(), "no handler process runs the call");
    ScriptCase::kill(&mut server);
    let left = ProcessTree::left_running(&handlers, ScriptCase::EXIT_LIMIT).expect("process list");
    ScriptCase::end_left(&left);
    assert!(left.is_empty(), "handlers {left:?} outlived their server");
}

fn a_handler_that_still_starts_ends_with_its_server(case: ScriptCase) {
    if !case.available() {
        return;
    }
    let (_project, mut server) = case.served();
    let _call = server.ask(ScriptCase::FOREVER_ROUTE);
    let handlers = StartingHandler::first_seen(&server);
    assert!(!handlers.is_empty(), "no handler process starts");
    ScriptCase::kill(&mut server);
    let left = ProcessTree::left_running(&handlers, ScriptCase::EXIT_LIMIT).expect("process list");
    ScriptCase::end_left(&left);
    assert!(left.is_empty(), "handlers {left:?} outlived their server");
}

fn a_slow_call_still_answers(case: ScriptCase) {
    if !case.available() {
        return;
    }
    let (_project, server) = case.served();
    let mut answer = String::new();
    server
        .ask(ScriptCase::SLOW_ROUTE)
        .read_to_string(&mut answer)
        .expect("answer");
    assert!(answer.contains(ScriptCase::FINISHED), "{answer}");
}

one_test_per_case!(
    handler_orphans_scripts_killed_server,
    a_call_in_flight_ends_with_its_server,
    all ScriptCase::ALL_KILLED,
    [
        javascript_warm => ScriptCase::warm(ScriptController::JAVASCRIPT),
        javascript_process => ScriptCase::process(ScriptController::JAVASCRIPT),
        typescript_warm => ScriptCase::warm(ScriptController::TYPESCRIPT),
        typescript_process => ScriptCase::process(ScriptController::TYPESCRIPT),
        python_warm => ScriptCase::warm(ScriptController::PYTHON),
        python_process => ScriptCase::process(ScriptController::PYTHON),
        ruby_warm => ScriptCase::warm(ScriptController::RUBY),
        ruby_process => ScriptCase::process(ScriptController::RUBY),
        lua_warm => ScriptCase::warm(ScriptController::LUA),
        lua_process => ScriptCase::process(ScriptController::LUA),
        php_warm => ScriptCase::warm(ScriptController::PHP),
        php_process => ScriptCase::process(ScriptController::PHP),
    ]
);

one_test_per_case!(
    handler_orphans_scripts_starting_handler,
    a_handler_that_still_starts_ends_with_its_server,
    all ScriptCase::ALL_PROCESS,
    [
        javascript => ScriptCase::process(ScriptController::JAVASCRIPT),
        typescript => ScriptCase::process(ScriptController::TYPESCRIPT),
        python => ScriptCase::process(ScriptController::PYTHON),
        ruby => ScriptCase::process(ScriptController::RUBY),
        lua => ScriptCase::process(ScriptController::LUA),
        php => ScriptCase::process(ScriptController::PHP),
    ]
);

one_test_per_case!(
    handler_orphans_scripts_slow_call,
    a_slow_call_still_answers,
    all ScriptCase::ALL_PROCESS,
    [
        javascript => ScriptCase::process(ScriptController::JAVASCRIPT),
        typescript => ScriptCase::process(ScriptController::TYPESCRIPT),
        python => ScriptCase::process(ScriptController::PYTHON),
        ruby => ScriptCase::process(ScriptController::RUBY),
        lua => ScriptCase::process(ScriptController::LUA),
        php => ScriptCase::process(ScriptController::PHP),
    ]
);
