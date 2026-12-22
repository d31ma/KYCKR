use crate::backend_support::RunningBackend;
use crate::served_project::ProbeProject;
use std::error::Error;
use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

struct OldSettingProbe {
    project: ProbeProject,
    folder: tempfile::TempDir,
    other: tempfile::TempDir,
}

impl OldSettingProbe {
    const APPLICATION_PATH: &'static str = "server/application.json";
    const ENVIRONMENT_PATH: &'static str = ".env";
    const CONTROLLER_PATH: &'static str = "server/controllers/UploadController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/upload')\nexport class UploadController {\n  @Public\n  @PostRoute\n  postUpload(@FromBodyFile file) {\n    return { path: file }\n  }\n}\n";
    const SETUP_PATH: &'static str = "server/tests/UploadTestSetup.js";
    const SETUP: &'static str =
        "@TestSetup()\nclass UploadTestSetup {\n  static configure() { return {}; }\n}\n";
    const UNIT_PATH: &'static str = "server/tests/UploadTest.js";
    const UNIT: &'static str = "@Test(UploadTestSetup)\nexport default class UploadTest {\n  async testAnswersThePath() {\n    Assert.equals('/a/file', new UploadController().postUpload('/a/file').path)\n  }\n}\n";
    const WARNING: &'static str = "KY2242";
    const PROPERTY: &'static str = "handlers.bodyfile.folder";
    const ANSWER_SECONDS: u64 = 60;

    fn old_name(words: &[&str]) -> String {
        [&["YON", "HANDLERS"], words].concat().join("_")
    }

    fn folder_name() -> String {
        Self::old_name(&["BODYFILE", "FOLDER"])
    }

    fn with_folder(folder: &str, other: tempfile::TempDir) -> Result<Self, Box<dyn Error>> {
        let application = serde_json::json!({
            "cohesion": { "check": false },
            "handlers": { "bodyfile": { "folder": folder, "public": true } },
        })
        .to_string();
        let project = ProbeProject::server_only(&[
            (Self::APPLICATION_PATH, &application),
            (Self::CONTROLLER_PATH, Self::CONTROLLER),
            (Self::SETUP_PATH, Self::SETUP),
            (Self::UNIT_PATH, Self::UNIT),
        ])?;
        std::fs::write(
            project.root()?.join(Self::ENVIRONMENT_PATH),
            format!("{}={}\n", Self::folder_name(), other.path().display()),
        )?;
        Ok(Self {
            project,
            folder: tempfile::tempdir()?,
            other,
        })
    }

    fn new() -> Result<Self, Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let text = folder.path().display().to_string();
        let probe = Self::with_folder(&text, tempfile::tempdir()?)?;
        Ok(Self { folder, ..probe })
    }

    fn warnings(lines: &[String]) -> Vec<&String> {
        lines
            .iter()
            .filter(|line| line.contains(Self::WARNING))
            .collect()
    }

    fn body_files(folder: &Path) -> Result<usize, Box<dyn Error>> {
        let mut found = 0;
        for run in std::fs::read_dir(folder)? {
            let run = run?.path();
            if run.is_dir() {
                found += std::fs::read_dir(run)?
                    .filter_map(Result::ok)
                    .filter(|entry| entry.file_name() != "lock")
                    .count();
            }
        }
        Ok(found)
    }

    fn wait_for_file(folder: &Path) -> Result<usize, Box<dyn Error>> {
        for _ in 0..100 {
            let found = Self::body_files(folder)?;
            if found > 0 {
                return Ok(found);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(0)
    }

    fn half_sent(&self, port: u16) -> Result<TcpStream, Box<dyn Error>> {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        stream.set_read_timeout(Some(Duration::from_secs(Self::ANSWER_SECONDS)))?;
        let head = format!(
            "POST /upload HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{}: {}\r\nContent-Length: 8\r\nConnection: close\r\n\r\nhalf",
            ProbeProject::SECRET_HEADER,
            self.project.secret()?
        );
        stream.write_all(head.as_bytes())?;
        Ok(stream)
    }

    fn test_lines(mut command: Command) -> Result<(bool, Vec<String>), Box<dyn Error>> {
        let output = command.output()?;
        let lines = String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(str::to_owned)
            .collect();
        Ok((output.status.success(), lines))
    }
}

#[test]
fn the_property_chooses_the_folder_and_an_old_name_gives_one_warning() -> Result<(), Box<dyn Error>>
{
    let probe = OldSettingProbe::new()?;
    let mut command = probe.project.command(&[]);
    command.env(OldSettingProbe::folder_name(), probe.other.path());
    command.env(
        OldSettingProbe::old_name(&["DEADLINESECONDS"]),
        "not-to-be-printed",
    );
    let (mut backend, port) = ProbeProject::port_or_refusal(command)??;
    let mut stream = probe.half_sent(port)?;
    let in_folder = OldSettingProbe::wait_for_file(probe.folder.path())?;
    let in_other = std::fs::read_dir(probe.other.path())?.count();
    stream.write_all(b"done")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    let lines = backend.all_lines();
    backend.stop()?;
    assert_eq!(in_folder, 1);
    assert_eq!(in_other, 0);
    assert!(answer.starts_with(ProbeProject::OK), "{answer}");
    let warnings = OldSettingProbe::warnings(&lines);
    assert_eq!(warnings.len(), 1, "{lines:?}");
    let warning = warnings[0];
    assert!(warning.contains(&OldSettingProbe::folder_name()));
    assert!(warning.contains(OldSettingProbe::PROPERTY), "{warning}");
    assert!(warning.contains("handlers.deadlineseconds"), "{warning}");
    let other = probe.other.path().display().to_string();
    assert!(!warning.contains(&other), "{warning}");
    assert!(!warning.contains("not-to-be-printed"), "{warning}");
    Ok(())
}

#[test]
fn a_name_that_a_property_asks_for_gives_no_warning() -> Result<(), Box<dyn Error>> {
    let placeholder = format!("${{{}}}", OldSettingProbe::folder_name());
    let probe = OldSettingProbe::with_folder(&placeholder, tempfile::tempdir()?)?;
    let (mut backend, port) = probe.project.ready(&[])?;
    let stream = probe.half_sent(port)?;
    let in_other = OldSettingProbe::wait_for_file(probe.other.path())?;
    drop(stream);
    let lines = backend.all_lines();
    backend.stop()?;
    assert_eq!(in_other, 1);
    assert!(OldSettingProbe::warnings(&lines).is_empty(), "{lines:?}");
    Ok(())
}

#[test]
fn the_test_command_gives_the_same_warning() -> Result<(), Box<dyn Error>> {
    let probe = OldSettingProbe::new()?;
    let mut command = probe.project.tool_command(&["test"]);
    command.arg(probe.project.root()?);
    let (passed, lines) = OldSettingProbe::test_lines(command)?;
    assert!(passed, "{lines:?}");
    let warnings = OldSettingProbe::warnings(&lines);
    assert_eq!(warnings.len(), 1, "{lines:?}");
    assert!(
        warnings[0].contains(OldSettingProbe::PROPERTY),
        "{}",
        warnings[0]
    );
    Ok(())
}

#[test]
fn a_project_without_old_names_gives_no_warning() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::new()?;
    let (mut backend, _port) = project.ready(&[])?;
    let lines = backend.all_lines();
    backend.stop()?;
    assert!(
        lines
            .iter()
            .any(|line| line.contains(RunningBackend::READY))
    );
    assert!(OldSettingProbe::warnings(&lines).is_empty(), "{lines:?}");
    Ok(())
}

#[test]
fn an_old_name_without_the_property_is_named_before_the_refusal() -> Result<(), Box<dyn Error>> {
    let probe = OldSettingProbe::new()?;
    let settings = probe
        .project
        .root()?
        .join(OldSettingProbe::APPLICATION_PATH);
    std::fs::write(
        settings,
        r#"{"cohesion":{"check":false},"handlers":{"bodyfile":{"public":true}}}"#,
    )?;
    let refusal = ProbeProject::refusal(probe.project.command(&[]))?;
    assert!(refusal.contains("KY2210"), "{refusal}");
    assert!(refusal.contains(OldSettingProbe::WARNING), "{refusal}");
    assert!(refusal.contains(OldSettingProbe::PROPERTY), "{refusal}");
    Ok(())
}
