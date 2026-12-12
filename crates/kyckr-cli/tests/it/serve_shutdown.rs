use crate::backend_control::ControlledBackend;
use crate::backend_support::{BackendProject, RunningBackend, TestResult};
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::process_tree::ProcessTree;
use crate::shutdown_project::ShutdownProject;
use std::time::{Duration, Instant};
use yckr_contracts::ProductState;

#[test]
fn a_start_failure_under_the_link_shows_its_problem_once_and_never_reports_ready() -> TestResult {
    let project = ShutdownProject::with(BackendProject::CONTROLLER_PATH, ShutdownProject::BROKEN)?;
    let mut linked = project.started(ShutdownProject::DEVELOPMENT)?;
    linked.backend.wait_for(
        ShutdownProject::DUPLICATE,
        Duration::from_secs(RunningBackend::REFUSAL_SECONDS),
    )?;
    let exited = linked.backend.exited()?;
    let states = linked.states_until_closed();
    let lines = linked.backend.all_lines();
    let problems = lines
        .iter()
        .filter(|line| line.contains(ShutdownProject::DUPLICATE))
        .count();
    let stray = linked.connection.stray_lines();
    assert_eq!(
        exited.and_then(|status| status.code()),
        Some(1),
        "{lines:?}"
    );
    assert!(!states.contains(&ProductState::Ready), "{states:?}");
    assert_eq!(problems, 1, "{lines:?}");
    assert!(stray.is_empty(), "{stray:?}");
    Ok(())
}

#[test]
fn a_launcher_input_that_closes_without_a_shutdown_ends_requests_at_the_one_second_grace()
-> TestResult {
    let project = ShutdownProject::with_slow(ShutdownProject::SHORT_WAIT_MS)?;
    let (mut linked, address, secret) = project.linked(ShutdownProject::DEVELOPMENT)?;
    let slow = ShutdownProject::slow_answer_in_flight(&address, &secret);
    linked.connection.close();
    let closed = Instant::now();
    let answer = ShutdownProject::joined(slow)?;
    let answered = closed.elapsed();
    let exited = linked
        .backend
        .exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    assert!(answer.starts_with(ShutdownProject::UNAVAILABLE), "{answer}");
    assert!(
        answered < ShutdownProject::INPUT_ENDED_STOP,
        "answered after {answered:?}: {answer}"
    );
    assert_eq!(
        exited.and_then(|status| status.code()),
        Some(ControlledBackend::INPUT_ENDED_EXIT)
    );
    Ok(())
}

fn drains_on(signal: &str) {
    let drained = drained_on(signal);
    assert!(drained.is_ok(), "{drained:?}");
}

fn drained_on(signal: &str) -> TestResult {
    let project = ShutdownProject::with_slow(ShutdownProject::SHORT_WAIT_MS)?;
    let (mut linked, address, secret) = project.linked(ShutdownProject::DEVELOPMENT)?;
    let slow = ShutdownProject::slow_answer_in_flight(&address, &secret);
    RunningBackend::send_signal(linked.backend.pid(), signal)?;
    let answer = ShutdownProject::joined(slow)?;
    let exited = linked
        .backend
        .exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    assert!(answer.starts_with(ShutdownProject::ANSWERED), "{answer}");
    assert!(answer.ends_with(ShutdownProject::LATE), "{answer}");
    assert_eq!(exited.and_then(|status| status.code()), Some(0));
    Ok(())
}

one_test_per_case!(
    a_signal_before_a_shutdown_drains_with_the_full_grace,
    drains_on,
    all ShutdownProject::SIGNALS,
    [
        on_sigterm => "TERM",
        on_sigint => "INT",
    ]
);

#[test]
fn a_shutdown_with_no_grace_left_ends_kyckr_at_once() -> TestResult {
    let project = ShutdownProject::with_slow(ShutdownProject::SHORT_WAIT_MS)?;
    let (mut linked, address, secret) = project.linked(ShutdownProject::DEVELOPMENT)?;
    let slow = ShutdownProject::slow_answer_in_flight(&address, &secret);
    let stopped = Instant::now();
    linked.connection.shutdown(ShutdownProject::NO_GRACE_MS)?;
    linked.connection.close();
    let exited = linked
        .backend
        .exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    let took = stopped.elapsed();
    let answer = ShutdownProject::joined(slow)?;
    assert!(answer.starts_with(ShutdownProject::UNAVAILABLE), "{answer}");
    assert!(took < ShutdownProject::NO_GRACE_STOP, "{took:?}");
    assert_eq!(exited.and_then(|status| status.code()), Some(0));
    Ok(())
}

fn answers_in_flight(arguments: &[&str]) {
    let answered = answered_in_flight(arguments);
    assert!(answered.is_ok(), "{answered:?}");
}

fn answered_in_flight(arguments: &[&str]) -> TestResult {
    let project = ShutdownProject::with_slow(ShutdownProject::SHORT_WAIT_MS)?;
    let (mut backend, address, secret) = project.served(arguments)?;
    let slow = ShutdownProject::slow_answer_in_flight(&address, &secret);
    RunningBackend::terminate(backend.pid());
    let answer = ShutdownProject::joined(slow)?;
    let exited = backend.exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    assert!(answer.starts_with(ShutdownProject::ANSWERED), "{answer}");
    assert!(answer.ends_with(ShutdownProject::LATE), "{answer}");
    assert_eq!(exited.and_then(|status| status.code()), Some(0));
    Ok(())
}

one_test_per_case!(
    a_slow_request_in_flight_at_shutdown_gets_its_full_answer,
    answers_in_flight,
    all [ShutdownProject::DEVELOPMENT, ShutdownProject::PRODUCTION],
    [
        from_kyckr_serve => ShutdownProject::DEVELOPMENT,
        from_kyckr_serve_production => ShutdownProject::PRODUCTION,
    ]
);

fn stops_with_an_open_stream(arguments: &[&str]) {
    let stopped = stopped_with_an_open_stream(arguments);
    assert!(stopped.is_ok(), "{stopped:?}");
}

fn stopped_with_an_open_stream(arguments: &[&str]) -> TestResult {
    if !HandlerToolchain::checked(ShutdownProject::PYTHON, ShutdownProject::VERSION) {
        return Ok(());
    }
    let project = ShutdownProject::with(ShutdownProject::FOREVER_PATH, ShutdownProject::FOREVER)?;
    let (mut backend, address, secret) = project.served(arguments)?;
    let _stream = ShutdownProject::open_stream(&address, &secret)?;
    let tree = ProcessTree::with_descendants(backend.pid())?;
    let signalled = Instant::now();
    RunningBackend::terminate(backend.pid());
    let exited = backend.exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    let took = signalled.elapsed();
    let children = tree.get(1..).unwrap_or_default();
    let left = ProcessTree::left_running(children, ShutdownProject::CHILD_WAIT)?;
    assert_eq!(exited.and_then(|status| status.code()), Some(0));
    assert!(took < ShutdownProject::STREAM_STOP, "{took:?}");
    assert!(left.is_empty(), "children left running: {left:?}");
    Ok(())
}

one_test_per_case!(
    sigterm_with_an_open_handler_stream_stops_at_once,
    stops_with_an_open_stream,
    all [ShutdownProject::DEVELOPMENT, ShutdownProject::PRODUCTION],
    [
        in_kyckr_serve => ShutdownProject::DEVELOPMENT,
        in_kyckr_serve_production => ShutdownProject::PRODUCTION,
    ]
);

fn ends_within_the_grace(arguments: &[&str]) {
    let ended = ended_within_the_grace(arguments);
    assert!(ended.is_ok(), "{ended:?}");
}

fn ended_within_the_grace(arguments: &[&str]) -> TestResult {
    let project = ShutdownProject::with_slow(ShutdownProject::OVER_GRACE_WAIT_MS)?;
    let (mut linked, address, secret) = project.linked(arguments)?;
    let slow = ShutdownProject::slow_answer_in_flight(&address, &secret);
    let stopped = Instant::now();
    linked.connection.shutdown(ShutdownProject::GRACE_MS)?;
    let exited = linked
        .backend
        .exit_within(Duration::from_secs(ShutdownProject::EXIT_SECONDS))?;
    let took = stopped.elapsed();
    let answer = ShutdownProject::joined(slow)?;
    assert_eq!(exited.and_then(|status| status.code()), Some(0));
    assert!(took < ShutdownProject::OVER_GRACE_STOP, "{took:?}");
    assert!(
        answer.starts_with(ShutdownProject::UNAVAILABLE),
        "took {took:?}, answer {answer:?}"
    );
    Ok(())
}

one_test_per_case!(
    a_request_slower_than_the_grace_ends_within_one_grace,
    ends_within_the_grace,
    all [ShutdownProject::DEVELOPMENT, ShutdownProject::PRODUCTION],
    [
        in_kyckr_serve => ShutdownProject::DEVELOPMENT,
        in_kyckr_serve_production => ShutdownProject::PRODUCTION,
    ]
);
