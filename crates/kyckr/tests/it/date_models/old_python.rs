use crate::support::program_probe::ProgramProbe;
use std::process::Command;

struct OldPython;

impl OldPython {
    const PROGRAM: &'static str = "python3";
    const RUNNER: &'static str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../kyckr-handler/src/handler/adapters/python_runner.py"
    );
    const READS_A_DATE: &'static str = r"import datetime
import importlib.util
import sys

spec = importlib.util.spec_from_file_location('runner', sys.argv[1])
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)
sys.version_info = (3, 10, 14)
runner.YonModels.read(datetime.date, '2026-12-29')
";

    fn error() -> String {
        let output = Command::new(Self::PROGRAM)
            .args(["-B", "-c", Self::READS_A_DATE, Self::RUNNER, "project"])
            .output()
            .expect("python runs");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

#[test]
fn an_old_python_says_which_version_a_date_field_needs() {
    if !ProgramProbe::answers(OldPython::PROGRAM, "--version") {
        eprintln!("skipping: {} is unavailable", OldPython::PROGRAM);
        return;
    }
    let error = OldPython::error();
    let expected = "A datetime, date or time field needs Python 3.11 or later. This handler runs on Python 3.10.";
    assert!(error.contains(expected), "{error}");
}
