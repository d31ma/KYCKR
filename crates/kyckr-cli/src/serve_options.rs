use std::path::PathBuf;
use yckr_cli::control::ControlTransport;

pub struct ServeOptions {
    pub production: bool,
    pub port: Option<u16>,
    pub key_file: Option<PathBuf>,
    pub control: Option<ControlTransport>,
    pub profiles: Vec<String>,
    pub isolation_floor: String,
    pub egress_floor: String,
    pub runtime_hosts: Vec<String>,
}
