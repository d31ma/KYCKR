use kyckr::{BackendToolchains, Failure, HandlerSupervisorOptions};
use std::path::Path;
use yckr_cli::{CommandWords, ToolchainReport};

pub struct BackendDoctorCommand;

impl BackendDoctorCommand {
    const PRODUCT: &'static str = CommandWords::YCKR.backend;

    pub fn execute(project: &Path, json: bool) -> Result<(), Failure> {
        let root = ToolchainReport::existing_project(project, Self::PRODUCT)?;
        let options = HandlerSupervisorOptions::from_environment()?;
        let toolchains = BackendToolchains::discover(&root)?.probe(&options)?;
        ToolchainReport::new(toolchains).print(json);
        Ok(())
    }
}
