use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::fake_programs::FakePrograms;
use crate::handler_toolchain::HandlerToolchain;
use crate::linked_serve::LinkedServe;
use std::error::Error;
use std::time::{Duration, Instant};
use yckr_contracts::ProductState;

struct StartStop {
    project: BackendProject,
    programs: FakePrograms,
}

impl StartStop {
    const BIND_STOP_BOUND: Duration = Duration::from_secs(16);
    const CUT_BOUND: Duration = Duration::from_secs(13);
    const CUT_AT_LEAST: Duration = Duration::from_secs(9);
    const PROBE_STOP_BOUND: Duration = Duration::from_secs(8);
    const FORCED_BOUND: Duration = Duration::from_secs(5);
    const STARTUP_BOUND: Duration = Duration::from_mins(1);
    const SECOND_SIGNAL_GAP: Duration = Duration::from_millis(300);
    const FORCED_EXIT: i32 = 130;
    const INTERRUPT: &'static str = "INT";
    const TERMINATE: &'static str = "TERM";
    const PROBE_REFUSED: &'static str = "KY2101";
    const START_STOPPED: &'static str = "KY2116";
    const GO_CONTROLLER_PATH: &'static str = "server/controllers/StockController.go";
    const GO_CONTROLLER: &'static str = "// @RequestRoute(\"/stock\")\n// @Public\ntype StockController struct {\n}\n\n// @GetRoute\nfunc (controller *StockController) GetStock() any {\n\treturn []int{1, 2}\n}\n";
    const APPLICATION_PATH: &'static str = "server/application.json";
    const STORE: &'static str = "store-root";
    const SHUTDOWN_EVENT: &'static str = "\"event\":\"runtime.shutdown_requested\"";
    const SERVE_COMMAND: &'static str = "\"command\":\"serve\"";
    const PRODUCTION: &'static str = "--production";
    const VERSION: &'static str = "version";

    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            project: BackendProject::new()?,
            programs: FakePrograms::new()?,
        })
    }

    fn with_hanging_node() -> Result<Self, Box<dyn Error>> {
        let case = Self::new()?;
        case.programs
            .write(FakePrograms::NODE, FakePrograms::HANGING_NODE)?;
        Ok(case)
    }

    fn with_slow_go() -> Result<Self, Box<dyn Error>> {
        let case = Self::new()?;
        case.project
            .write(Self::GO_CONTROLLER_PATH, Self::GO_CONTROLLER)?;
        case.programs
            .write(FakePrograms::GO, FakePrograms::SLOW_GO)?;
        Ok(case)
    }

    fn with_slow_storage_check() -> Result<Self, Box<dyn Error>> {
        let case = Self::new()?;
        let program = kyckr::StorageProgram::NAMES[0];
        case.programs.write(program, FakePrograms::SLOW_CHECK)?;
        let store = case.programs.folder().join(Self::STORE);
        std::fs::create_dir_all(&store)?;
        let settings = serde_json::json!({
            "datasource": {"driver": program, "url": std::fs::canonicalize(&store)?.display().to_string()}
        });
        case.project
            .write(Self::APPLICATION_PATH, &settings.to_string())?;
        Ok(case)
    }

    fn linked(&self) -> Result<LinkedServe, Box<dyn Error>> {
        let mut command = self.project.command(&[]);
        self.programs.put_first_on_path(&mut command)?;
        LinkedServe::start(command)
    }

    fn production(&self) -> Result<RunningBackend, Box<dyn Error>> {
        let mut command = self.project.command(&[Self::PRODUCTION]);
        self.programs.put_first_on_path(&mut command)?;
        RunningBackend::start(command)
    }

    fn ended(linked: &mut LinkedServe, limit: Duration) -> Result<(i32, Duration), Box<dyn Error>> {
        let started = Instant::now();
        let exited = linked.backend.exit_within(limit)?;
        let took = started.elapsed();
        let status = exited.ok_or_else(|| format!("kyckr did not exit within {limit:?}"))?;
        Ok((status.code().ok_or("kyckr ended by a signal")?, took))
    }

    fn folder_name(&self) -> Result<String, Box<dyn Error>> {
        let root = self.project.root()?;
        let name = root.file_name().ok_or("the project has no folder name")?;
        Ok(name.to_string_lossy().into_owned())
    }
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn a_stop_during_bind_cuts_it_after_ten_seconds_and_ends_the_probe() -> TestResult {
    let case = StartStop::with_hanging_node()?;
    let mut linked = case.linked()?;
    let probe = FakePrograms::child_running(linked.backend.pid(), FakePrograms::HANGING_PROBE)?;
    RunningBackend::send_signal(linked.backend.pid(), StartStop::INTERRUPT)?;
    let (code, took) = StartStop::ended(&mut linked, StartStop::BIND_STOP_BOUND)?;
    let states = linked.states_until_closed();
    let (now, later) = FakePrograms::left_now_and_later(&[probe])?;
    assert_eq!(code, 0, "{:?}", linked.backend.all_lines());
    assert!(took >= StartStop::CUT_AT_LEAST, "{took:?}");
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(now.is_empty(), "the probe was left: {now:?}");
    assert!(later.is_empty(), "the probe was left 5 s later: {later:?}");
    Ok(())
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn a_probe_ended_by_sigint_reads_as_a_stop() -> TestResult {
    let case = StartStop::with_hanging_node()?;
    let mut linked = case.linked()?;
    let probe = FakePrograms::child_running(linked.backend.pid(), FakePrograms::HANGING_PROBE)?;
    RunningBackend::send_signal(probe, StartStop::INTERRUPT)?;
    let (code, _took) = StartStop::ended(&mut linked, StartStop::PROBE_STOP_BOUND)?;
    let states = linked.states_until_closed();
    let lines = linked.backend.all_lines();
    let (now, later) = FakePrograms::left_now_and_later(&[probe])?;
    assert_eq!(code, 0, "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains(StartStop::PROBE_REFUSED)),
        "{lines:?}"
    );
    assert!(
        !lines
            .iter()
            .any(|line| line.contains(StartStop::START_STOPPED)),
        "{lines:?}"
    );
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(now.is_empty(), "the probe was left: {now:?}");
    assert!(later.is_empty(), "the probe was left 5 s later: {later:?}");
    Ok(())
}

#[test]
fn a_probe_that_fails_still_refuses_the_start() -> TestResult {
    let case = StartStop::new()?;
    case.programs
        .write(FakePrograms::NODE, FakePrograms::FAILING)?;
    let mut linked = case.linked()?;
    let (code, _took) = StartStop::ended(&mut linked, FakePrograms::FIND_WAIT)?;
    let states = linked.states_until_closed();
    let lines = linked.backend.all_lines();
    assert_eq!(code, 1, "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains(StartStop::PROBE_REFUSED)),
        "{lines:?}"
    );
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(!states.contains(&ProductState::Stopping), "{states:?}");
    Ok(())
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn closed_input_during_bind_stops_the_backend_within_its_bound() -> TestResult {
    let case = StartStop::with_hanging_node()?;
    let mut linked = case.linked()?;
    let probe = FakePrograms::child_running(linked.backend.pid(), FakePrograms::HANGING_PROBE)?;
    linked.connection.close();
    let (code, _took) = StartStop::ended(&mut linked, StartStop::BIND_STOP_BOUND)?;
    let states = linked.states_until_closed();
    let (now, later) = FakePrograms::left_now_and_later(&[probe])?;
    assert_eq!(
        code,
        ControlledBackend::INPUT_ENDED_EXIT,
        "{:?}",
        linked.backend.all_lines()
    );
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(now.is_empty(), "the probe was left: {now:?}");
    assert!(later.is_empty(), "the probe was left 5 s later: {later:?}");
    Ok(())
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn a_second_signal_during_bind_exits_at_once_with_the_forced_code() -> TestResult {
    let case = StartStop::with_hanging_node()?;
    let mut linked = case.linked()?;
    let probe = FakePrograms::child_running(linked.backend.pid(), FakePrograms::HANGING_PROBE)?;
    RunningBackend::send_signal(linked.backend.pid(), StartStop::INTERRUPT)?;
    std::thread::sleep(StartStop::SECOND_SIGNAL_GAP);
    RunningBackend::send_signal(linked.backend.pid(), StartStop::INTERRUPT)?;
    let (code, _took) = StartStop::ended(&mut linked, StartStop::FORCED_BOUND)?;
    let (now, later) = FakePrograms::left_now_and_later(&[probe])?;
    assert_eq!(
        code,
        StartStop::FORCED_EXIT,
        "{:?}",
        linked.backend.all_lines()
    );
    assert!(now.is_empty(), "the probe was left: {now:?}");
    assert!(later.is_empty(), "the probe was left 5 s later: {later:?}");
    Ok(())
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn a_stop_during_a_slow_handler_compile_ends_the_backend_at_the_cut() -> TestResult {
    let case = StartStop::with_slow_go()?;
    let mut linked = case.linked()?;
    let compiler = FakePrograms::child_running(linked.backend.pid(), FakePrograms::SLOW_COMMAND)?;
    RunningBackend::send_signal(linked.backend.pid(), StartStop::INTERRUPT)?;
    let (code, took) = StartStop::ended(&mut linked, StartStop::CUT_BOUND)?;
    let states = linked.states_until_closed();
    let (now, later) = FakePrograms::left_now_and_later(&[compiler])?;
    assert_eq!(code, 0, "{:?}", linked.backend.all_lines());
    assert!(took < StartStop::CUT_BOUND, "{took:?}");
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(now.is_empty(), "the compiler was left: {now:?}");
    assert!(
        later.is_empty(),
        "the compiler was left 5 s later: {later:?}"
    );
    Ok(())
}

#[test]
#[ignore = "waits for KY fix: KY-STOP1, kyckr serve must handle a stop during start-up"]
fn a_stop_while_the_storage_program_check_hangs_ends_the_backend_at_the_cut() -> TestResult {
    let case = StartStop::with_slow_storage_check()?;
    let mut linked = case.linked()?;
    let check = FakePrograms::child_running(linked.backend.pid(), FakePrograms::SLOW_COMMAND)?;
    RunningBackend::send_signal(linked.backend.pid(), StartStop::INTERRUPT)?;
    let (code, _took) = StartStop::ended(&mut linked, StartStop::CUT_BOUND)?;
    let states = linked.states_until_closed();
    let (now, later) = FakePrograms::left_now_and_later(&[check])?;
    assert_eq!(code, 0, "{:?}", linked.backend.all_lines());
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert!(now.is_empty(), "the check was left: {now:?}");
    assert!(later.is_empty(), "the check was left 5 s later: {later:?}");
    Ok(())
}

#[test]
fn a_stop_during_the_start_handler_compile_ends_kyckr_serve_production_after_its_start_up()
-> TestResult {
    if !HandlerToolchain::checked(FakePrograms::GO, StartStop::VERSION) {
        return Ok(());
    }
    let real = FakePrograms::real(FakePrograms::GO).ok_or("go is not on PATH")?;
    let case = StartStop::new()?;
    case.project
        .write(StartStop::GO_CONTROLLER_PATH, StartStop::GO_CONTROLLER)?;
    case.programs.write_late(FakePrograms::GO, &real)?;
    let mut backend = case.production()?;
    let folder = case.programs.folder().display().to_string();
    let tool = FakePrograms::child_running(backend.pid(), &folder)?;
    RunningBackend::send_signal(backend.pid(), StartStop::TERMINATE)?;
    let exited = backend.exit_within(StartStop::STARTUP_BOUND)?;
    let stderr = backend.all_lines().join("\n");
    let (now, later) = FakePrograms::left_now_and_later(&[tool])?;
    let running = FakePrograms::running_with(&case.folder_name()?)?;
    assert_eq!(exited.and_then(|status| status.code()), Some(0), "{stderr}");
    assert!(stderr.contains(StartStop::SHUTDOWN_EVENT), "{stderr}");
    assert!(stderr.contains(StartStop::SERVE_COMMAND), "{stderr}");
    assert!(now.is_empty(), "the tool was left: {now:?}");
    assert!(later.is_empty(), "the tool was left 5 s later: {later:?}");
    assert!(running.is_empty(), "{running:?}");
    Ok(())
}
