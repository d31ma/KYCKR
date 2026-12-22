use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(crate) type HandlerResult = Result<(), Box<dyn Error>>;

pub(crate) struct HandlerProject {
    _workspace: tempfile::TempDir,
    root: PathBuf,
}

impl HandlerProject {
    pub(crate) const LOG_EVENT: &'static str = "handler.log";
    const STATUS_CONTROLLER_PATH: &'static str = "server/controllers/StatusController.js";
    const STATUS_CONTROLLER: &'static str = "@RequestRoute(\"/api/status\")\n@Public\nclass StatusController {\n  /** @returns {string} */\n  @GetRoute\n  getStatus() { return 'ok'; }\n}\n";

    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        let workspace = tempfile::tempdir()?;
        let root = workspace.path().to_path_buf();
        Ok(Self {
            _workspace: workspace,
            root,
        })
    }

    pub(crate) fn in_folder(name: &str) -> Result<Self, Box<dyn Error>> {
        let workspace = tempfile::tempdir()?;
        let root = workspace.path().join(name);
        std::fs::create_dir_all(&root)?;
        Ok(Self {
            _workspace: workspace,
            root,
        })
    }

    pub(crate) fn write_status_controller(&self) -> HandlerResult {
        self.write(Self::STATUS_CONTROLLER_PATH, Self::STATUS_CONTROLLER)
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) -> HandlerResult {
        let path = self.root.join(relative);
        let folder = path.parent().ok_or("the file has no folder")?;
        std::fs::create_dir_all(folder)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    fn kyckr() -> Command {
        Command::new(env!("CARGO_BIN_EXE_kyckr"))
    }

    pub(crate) fn invoke(&self, source: &str) -> Command {
        let mut command = Self::kyckr();
        command
            .args(["handler", "invoke", source])
            .arg("--project")
            .arg(&self.root);
        command
    }

    pub(crate) fn invoke_with_json_diagnostics(&self, source: &str) -> Command {
        let mut command = Self::kyckr();
        command
            .args(["--diagnostic-format", "json", "handler", "invoke", source])
            .arg("--project")
            .arg(&self.root);
        command
    }

    pub(crate) fn kyckr_test(&self) -> Command {
        let mut command = Self::kyckr();
        command.arg("test").arg(&self.root);
        command
    }

    pub(crate) fn output(command: &mut Command) -> Result<Output, Box<dyn Error>> {
        Ok(command.output()?)
    }

    pub(crate) fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    pub(crate) fn response(output: &Output) -> Result<serde_json::Value, Box<dyn Error>> {
        assert!(output.status.success(), "{}", Self::text(&output.stderr));
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    pub(crate) fn body(output: &Output) -> Result<serde_json::Value, Box<dyn Error>> {
        let response = Self::response(output)?;
        let data = response["body"]["data"]
            .as_str()
            .ok_or("the response has no body data")?;
        Ok(serde_json::from_str(data)?)
    }

    pub(crate) fn events(text: &str) -> Vec<serde_json::Value> {
        text.lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|event| event["event"] == Self::LOG_EVENT)
            .collect()
    }
}
