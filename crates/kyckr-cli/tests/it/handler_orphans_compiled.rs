#![allow(clippy::expect_used)]

use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::process_tree::ProcessTree;
use crate::store_timing::{RunningServer, TimedProject};
use std::io::Read as _;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CompiledController {
    path: &'static str,
    source: &'static str,
    program: &'static str,
    version: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CompiledCase {
    controller: CompiledController,
    mode: &'static str,
}

impl CompiledController {
    const GO: Self = Self {
        path: "server/controllers/WorkController.go",
        source: r#"import (
	"time"
)

// @RequestRoute("/work")
// @Public
type WorkController struct {
}

// @GetRoute("/forever")
func (controller *WorkController) GetForever() string {
	for {
		time.Sleep(time.Second)
	}
}

// @GetRoute("/slow")
func (controller *WorkController) GetSlow() string {
	time.Sleep(2 * time.Second)
	return "finished"
}
"#,
        program: "go",
        version: "version",
    };
    const JAVA: Self = Self {
        path: "server/controllers/WorkController.java",
        source: r#"@RequestRoute("/work")
@Public
class WorkController {
    @GetRoute("/forever")
    String getForever() throws InterruptedException {
        while (true) {
            Thread.sleep(1000);
        }
    }

    @GetRoute("/slow")
    String getSlow() throws InterruptedException {
        Thread.sleep(2000);
        return "finished";
    }
}
"#,
        program: "javac",
        version: "-version",
    };
    const GROOVY: Self = Self {
        path: "server/controllers/WorkController.groovy",
        source: r"@RequestRoute('/work')
@Public
class WorkController {
    @GetRoute('/forever')
    String getForever() {
        while (true) {
            Thread.sleep(1000)
        }
    }

    @GetRoute('/slow')
    String getSlow() {
        Thread.sleep(2000)
        return 'finished'
    }
}
",
        program: "groovyc",
        version: CompiledCase::VERSION,
    };
    const KOTLIN: Self = Self {
        path: "server/controllers/WorkController.kt",
        source: r#"@RequestRoute("/work")
@Public
class WorkController {
    @GetRoute("/forever")
    fun getForever(): String {
        while (true) {
            Thread.sleep(1000)
        }
    }

    @GetRoute("/slow")
    fun getSlow(): String {
        Thread.sleep(2000)
        return "finished"
    }
}
"#,
        program: "kotlinc",
        version: "-version",
    };
    const CSHARP: Self = Self {
        path: "server/controllers/WorkController.cs",
        source: r#"[RequestRoute("/work")]
[Public]
class WorkController {
    [GetRoute("/forever")]
    public string GetForever() {
        while (true) {
            System.Threading.Thread.Sleep(1000);
        }
    }

    [GetRoute("/slow")]
    public string GetSlow() {
        System.Threading.Thread.Sleep(2000);
        return "finished";
    }
}
"#,
        program: "dotnet",
        version: CompiledCase::VERSION,
    };
    const FSHARP: Self = Self {
        path: "server/controllers/WorkController.fs",
        source: r#"[<RequestRoute("/work")>]
[<Public>]
type WorkController() =
    [<GetRoute("/forever")>]
    member this.GetForever() : string =
        while true do
            System.Threading.Thread.Sleep(1000)
        "never"

    [<GetRoute("/slow")>]
    member this.GetSlow() : string =
        System.Threading.Thread.Sleep(2000)
        "finished"
"#,
        program: "dotnet",
        version: CompiledCase::VERSION,
    };
    const RUST: Self = Self {
        path: "server/controllers/WorkController.rs",
        source: r#"#[RequestRoute("/work")]
#[Public]
struct WorkController {}
impl WorkController {
    fn new() -> Self { Self {} }

    #[GetRoute("/forever")]
    fn get_forever(&self) -> String {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    #[GetRoute("/slow")]
    fn get_slow(&self) -> String {
        std::thread::sleep(std::time::Duration::from_secs(2));
        String::from("finished")
    }
}
"#,
        program: "rustc",
        version: CompiledCase::VERSION,
    };
    const DART: Self = Self {
        path: "server/controllers/WorkController.dart",
        source: r#"@RequestRoute("/work")
@Public
class WorkController {
  @GetRoute("/forever")
  Future<String> getForever() async {
    while (true) {
      await Future.delayed(const Duration(seconds: 1));
    }
  }

  @GetRoute("/slow")
  Future<String> getSlow() async {
    await Future.delayed(const Duration(seconds: 2));
    return 'finished';
  }
}
"#,
        program: "dart",
        version: CompiledCase::VERSION,
    };
    const CPP: Self = Self {
        path: "server/controllers/WorkController.hpp",
        source: r#"#pragma once
#include <chrono>
#include <string>
#include <thread>

class [[RequestRoute("/work")]] [[Public]] WorkController {
public:
    [[GetRoute("/forever")]]
    std::string getForever() {
        while (true) {
            std::this_thread::sleep_for(std::chrono::seconds(1));
        }
    }

    [[GetRoute("/slow")]]
    std::string getSlow() {
        std::this_thread::sleep_for(std::chrono::seconds(2));
        return "finished";
    }
};
"#,
        program: "clang++",
        version: CompiledCase::VERSION,
    };
}

impl CompiledCase {
    const WARM: &'static str = "warm";
    const PROCESS: &'static str = "process";
    const ALL_KILLED: [Self; 16] = [
        Self::warm(CompiledController::GO),
        Self::process(CompiledController::GO),
        Self::warm(CompiledController::JAVA),
        Self::process(CompiledController::JAVA),
        Self::warm(CompiledController::GROOVY),
        Self::process(CompiledController::GROOVY),
        Self::warm(CompiledController::KOTLIN),
        Self::process(CompiledController::KOTLIN),
        Self::warm(CompiledController::CSHARP),
        Self::process(CompiledController::CSHARP),
        Self::warm(CompiledController::FSHARP),
        Self::process(CompiledController::FSHARP),
        Self::warm(CompiledController::RUST),
        Self::process(CompiledController::RUST),
        Self::warm(CompiledController::DART),
        Self::process(CompiledController::DART),
    ];
    const ALL_SLOW: [Self; 9] = [
        Self::process(CompiledController::GO),
        Self::process(CompiledController::JAVA),
        Self::process(CompiledController::GROOVY),
        Self::process(CompiledController::KOTLIN),
        Self::process(CompiledController::CSHARP),
        Self::process(CompiledController::FSHARP),
        Self::process(CompiledController::RUST),
        Self::process(CompiledController::DART),
        Self::process(CompiledController::CPP),
    ];
    const ALL_STARTING: [Self; 3] = [
        Self::process(CompiledController::JAVA),
        Self::process(CompiledController::GROOVY),
        Self::process(CompiledController::KOTLIN),
    ];
    const APPLICATION: &'static str = "server/application.json";
    const FOREVER_ROUTE: &'static str = "/work/forever";
    const SLOW_ROUTE: &'static str = "/work/slow";
    const FINISHED: &'static str = "finished";
    const VERSION: &'static str = "--version";
    const IN_FLIGHT_SETTLE: Duration = Duration::from_secs(2);
    const EXIT_LIMIT: Duration = Duration::from_secs(5);
    const START_LIMIT: Duration = Duration::from_mins(1);
    const START_POLL: Duration = Duration::from_millis(20);
    const HANDLER_MARK: &'static str = "KYCKR_HANDLER_PROTOCOL=1";

    const fn warm(controller: CompiledController) -> Self {
        Self {
            controller,
            mode: Self::WARM,
        }
    }

    const fn process(controller: CompiledController) -> Self {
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

    fn starting_handlers(server: &RunningServer) -> Vec<u32> {
        let started = Instant::now();
        let mut found = Self::marked_handlers(server);
        while found.is_empty() && started.elapsed() < Self::START_LIMIT {
            std::thread::sleep(Self::START_POLL);
            found = Self::marked_handlers(server);
        }
        found
    }

    fn marked_handlers(server: &RunningServer) -> Vec<u32> {
        let mut pids = Self::handlers_of(server);
        pids.retain(|pid| Self::is_handler(*pid));
        pids
    }

    fn is_handler(pid: u32) -> bool {
        ProcessTree::arguments_and_environment(pid)
            .is_ok_and(|text| text.contains(Self::HANDLER_MARK))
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

fn a_call_in_flight_ends_with_its_server(case: CompiledCase) {
    if !case.available() {
        return;
    }
    let (_project, mut server) = case.served();
    let _call = server.ask(CompiledCase::FOREVER_ROUTE);
    std::thread::sleep(CompiledCase::IN_FLIGHT_SETTLE);
    let handlers = CompiledCase::handlers_of(&server);
    assert!(!handlers.is_empty(), "no handler process runs the call");
    CompiledCase::kill(&mut server);
    let left =
        ProcessTree::left_running(&handlers, CompiledCase::EXIT_LIMIT).expect("process list");
    CompiledCase::end_left(&left);
    assert!(left.is_empty(), "handlers {left:?} outlived their server");
}

fn a_handler_that_still_starts_ends_with_its_server(case: CompiledCase) {
    if !case.available() {
        return;
    }
    let (_project, mut server) = case.served();
    let _call = server.ask(CompiledCase::FOREVER_ROUTE);
    let handlers = CompiledCase::starting_handlers(&server);
    assert!(!handlers.is_empty(), "no handler process starts");
    CompiledCase::kill(&mut server);
    let left =
        ProcessTree::left_running(&handlers, CompiledCase::START_LIMIT).expect("process list");
    CompiledCase::end_left(&left);
    assert!(left.is_empty(), "handlers {left:?} outlived their server");
}

fn a_slow_call_still_answers(case: CompiledCase) {
    if !case.available() {
        return;
    }
    let (_project, server) = case.served();
    let mut answer = String::new();
    server
        .ask(CompiledCase::SLOW_ROUTE)
        .read_to_string(&mut answer)
        .expect("answer");
    assert!(answer.contains(CompiledCase::FINISHED), "{answer}");
}

one_test_per_case!(
    handler_orphans_compiled_killed_server,
    a_call_in_flight_ends_with_its_server,
    all CompiledCase::ALL_KILLED,
    [
        go_warm => CompiledCase::warm(CompiledController::GO),
        go_process => CompiledCase::process(CompiledController::GO),
        java_warm => CompiledCase::warm(CompiledController::JAVA),
        java_process => CompiledCase::process(CompiledController::JAVA),
        groovy_warm => CompiledCase::warm(CompiledController::GROOVY),
        groovy_process => CompiledCase::process(CompiledController::GROOVY),
        kotlin_warm => CompiledCase::warm(CompiledController::KOTLIN),
        kotlin_process => CompiledCase::process(CompiledController::KOTLIN),
        csharp_warm => CompiledCase::warm(CompiledController::CSHARP),
        csharp_process => CompiledCase::process(CompiledController::CSHARP),
        fsharp_warm => CompiledCase::warm(CompiledController::FSHARP),
        fsharp_process => CompiledCase::process(CompiledController::FSHARP),
        rust_warm => CompiledCase::warm(CompiledController::RUST),
        rust_process => CompiledCase::process(CompiledController::RUST),
        dart_warm => CompiledCase::warm(CompiledController::DART),
        dart_process => CompiledCase::process(CompiledController::DART),
    ]
);

one_test_per_case!(
    handler_orphans_compiled_starting_handler,
    a_handler_that_still_starts_ends_with_its_server,
    all CompiledCase::ALL_STARTING,
    [
        java => CompiledCase::process(CompiledController::JAVA),
        groovy => CompiledCase::process(CompiledController::GROOVY),
        kotlin => CompiledCase::process(CompiledController::KOTLIN),
    ]
);

one_test_per_case!(
    handler_orphans_compiled_slow_call,
    a_slow_call_still_answers,
    all CompiledCase::ALL_SLOW,
    [
        go => CompiledCase::process(CompiledController::GO),
        java => CompiledCase::process(CompiledController::JAVA),
        groovy => CompiledCase::process(CompiledController::GROOVY),
        kotlin => CompiledCase::process(CompiledController::KOTLIN),
        csharp => CompiledCase::process(CompiledController::CSHARP),
        fsharp => CompiledCase::process(CompiledController::FSHARP),
        rust => CompiledCase::process(CompiledController::RUST),
        dart => CompiledCase::process(CompiledController::DART),
        cpp => CompiledCase::process(CompiledController::CPP),
    ]
);
