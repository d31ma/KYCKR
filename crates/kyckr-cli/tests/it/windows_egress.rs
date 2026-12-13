use std::error::Error;
use std::path::Path;
use std::process::Command;

pub struct WindowsEgress;

impl WindowsEgress {
    const APPLICATION_PATH: &'static str = "server/application.json";
    const FLOOR_FLAG: &'static str = "--egress-floor";
    const PROXY: &'static str = "proxy";

    pub fn proxied_where_unconfinable(
        command: &mut Command,
        project: &Path,
    ) -> Result<(), Box<dyn Error>> {
        if cfg!(windows) {
            Self::proxied(command, project)?;
        }
        Ok(())
    }

    pub fn proxied(command: &mut Command, project: &Path) -> Result<(), Box<dyn Error>> {
        Self::write_proxy_enforcement(project)?;
        command.args([Self::FLOOR_FLAG, Self::PROXY]);
        Ok(())
    }

    pub fn write_proxy_enforcement(project: &Path) -> Result<(), Box<dyn Error>> {
        let path = project.join(Self::APPLICATION_PATH);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| String::from("{}"));
        let mut application: serde_json::Value = serde_json::from_str(&text)?;
        application["egress"] = serde_json::json!({ "enforcement": Self::PROXY });
        std::fs::create_dir_all(path.parent().ok_or("the application file has no folder")?)?;
        std::fs::write(path, application.to_string())?;
        Ok(())
    }
}
