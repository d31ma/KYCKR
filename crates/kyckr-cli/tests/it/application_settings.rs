use serde_json::Value;
use std::error::Error;
use std::path::Path;

pub(crate) struct ApplicationSettings;

impl ApplicationSettings {
    pub(crate) const JAVASCRIPT: &'static str = "javascript";
    pub(crate) const PYTHON: &'static str = "python";
    const FILE: &'static str = "server/application.json";
    const EMPTY: &'static str = "{}";
    const RUNTIMES: &'static str = "runtimes";
    const HANDLERS: &'static str = "handlers";
    const LOG_LEVEL: &'static str = "loglevel";
    const DEADLINE_SECONDS: &'static str = "deadlineseconds";
    const SLOW_DISK_SECONDS: u64 = 300;

    pub(crate) fn set_runtime(
        project: &Path,
        language: &str,
        program: impl AsRef<Path>,
    ) -> Result<(), Box<dyn Error>> {
        let program = program.as_ref().to_string_lossy().into_owned();
        Self::set(project, Self::RUNTIMES, language, Value::from(program))
    }

    pub(crate) fn set_log_level(project: &Path, level: &str) -> Result<(), Box<dyn Error>> {
        Self::set(project, Self::HANDLERS, Self::LOG_LEVEL, Value::from(level))
    }

    pub(crate) fn allow_a_slow_disk(project: &Path) -> Result<(), Box<dyn Error>> {
        Self::set(
            project,
            Self::HANDLERS,
            Self::DEADLINE_SECONDS,
            Value::from(Self::SLOW_DISK_SECONDS),
        )
    }

    fn set(project: &Path, section: &str, key: &str, value: Value) -> Result<(), Box<dyn Error>> {
        let path = project.join(Self::FILE);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| String::from(Self::EMPTY));
        let mut document: Value = serde_json::from_str(&text)?;
        document[section][key] = value;
        std::fs::create_dir_all(path.parent().ok_or("the application file has no folder")?)?;
        std::fs::write(&path, serde_json::to_string_pretty(&document)?)?;
        Ok(())
    }
}
