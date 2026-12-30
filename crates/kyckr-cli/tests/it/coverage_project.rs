use crate::application_settings::ApplicationSettings;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

pub(crate) struct CoverageProject {
    workspace: tempfile::TempDir,
}

impl CoverageProject {
    const CONTROLLER_UNITS: &'static str = "../kyckr/tests/fixtures/controller-test-units";
    const BUN: &'static str = "bun";
    const GO: &'static str = "go";
    const KOTLIN: &'static str = "kotlinc";
    const PYTHON: &'static str = "python3";
    const WINDOWS_PYTHON: &'static str = "python";
    const GO_VERSION: &'static str = "version";
    const KOTLIN_VERSION: &'static str = "-version";
    const LONG_VERSION: &'static str = "--version";

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            workspace: tempfile::tempdir()?,
        })
    }

    pub(crate) fn with_controller_units(extension: &str) -> Result<Self, Box<dyn Error>> {
        let project = Self::new()?;
        let units = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(Self::CONTROLLER_UNITS)
            .join(extension);
        Self::copy_folder(&units, project.path())?;
        Ok(project)
    }

    pub(crate) fn path(&self) -> &Path {
        self.workspace.path()
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) -> Result<(), Box<dyn Error>> {
        let path = self.path().join(relative);
        let folder = path.parent().ok_or("the file has no folder")?;
        std::fs::create_dir_all(folder)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    pub(crate) fn take(&self, relative: &str) -> Result<String, Box<dyn Error>> {
        let path = self.path().join(relative);
        let contents = std::fs::read_to_string(&path)?;
        std::fs::remove_file(path)?;
        Ok(contents)
    }

    pub(crate) fn fails_with(&self, label: &str, expected: &[&str]) -> Result<(), Box<dyn Error>> {
        let output = self.test_with_coverage()?;
        let report = Self::report(&output);
        assert!(!output.status.success(), "{label}: {report}");
        Self::assert_contains(label, &report, expected);
        Ok(())
    }

    pub(crate) fn passes_with(&self, label: &str, expected: &[&str]) -> Result<(), Box<dyn Error>> {
        let output = self.test_with_coverage()?;
        let report = Self::report(&output);
        assert!(output.status.success(), "{label}: {report}");
        Self::assert_contains(label, &report, expected);
        Ok(())
    }

    pub(crate) fn available(program: &str) -> bool {
        HandlerToolchain::checked(Self::command_name(program), Self::version_flag(program))
    }

    pub(crate) fn copy_folder(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                Self::copy_folder(&entry.path(), &target)?;
                continue;
            }
            std::fs::copy(entry.path(), target)?;
        }
        Ok(())
    }

    fn test_with_coverage(&self) -> Result<Output, Box<dyn Error>> {
        ApplicationSettings::set_runtime(self.path(), ApplicationSettings::JAVASCRIPT, Self::BUN)?;
        ApplicationSettings::allow_a_slow_disk(self.path())?;
        Ok(Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["test", "--coverage"])
            .arg(self.path())
            .output()?)
    }

    fn report(output: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    fn assert_contains(label: &str, report: &str, expected: &[&str]) {
        for line in expected {
            assert!(
                report.contains(line),
                "{label}: expected {line:?} in {report}"
            );
        }
    }

    fn version_flag(program: &str) -> &'static str {
        match program {
            Self::GO => Self::GO_VERSION,
            Self::KOTLIN => Self::KOTLIN_VERSION,
            _ => Self::LONG_VERSION,
        }
    }

    fn command_name(program: &str) -> &str {
        if cfg!(windows) && program == Self::PYTHON {
            return Self::WINDOWS_PYTHON;
        }
        program
    }
}
