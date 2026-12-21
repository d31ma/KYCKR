use crate::backend_support::RunningBackend;
use crate::served_project::ProbeProject;
use serde_json::Value;
use std::error::Error;
use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::process::{Output, Stdio};
use std::time::Duration;

struct JobsCommands;

impl JobsCommands {
    const ADMIN_KEY: &'static str = "admin";
    const INPUT: &'static str = "{\"name\":\"secret-input-value\"}";
    const ANSWER_SECONDS: u64 = 60;
    const FILES: [(&'static str, &'static str); 6] = [
        (
            "server/application.json",
            r#"{"datasource":{"driver":"sqlite","url":"sqlite::memory:"},"cohesion":{"check":false}}"#,
        ),
        ("server/roles/Admin.js", "export default class Admin {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key === 'admin') {\n      return { user: 'ops-admin', roles: ['Admin'] }\n    }\n    return null\n  }\n}\n",
        ),
        (
            "server/models/Mirror.ts",
            "export interface Mirror {\n  name: string;\n}\n",
        ),
        (
            "server/controllers/JobsController.ts",
            "@RequestRoute(\"/jobs\")\n@Allow(Admin)\nexport class JobsController {\n  @PostRoute(\"/slow\")\n  @StartsJob(\"slow\")\n  postSlow(@FromBody input: Mirror): Mirror {\n    return input\n  }\n}\n",
        ),
        (
            "server/workers/slow.ts",
            "@Job({\"mostseconds\":120,\"mostatonce\":1,\"mostwaiting\":5})\nexport class Handler {\n  static async POST(mirror: Mirror) {\n    await new Promise((done) => setTimeout(done, 60000))\n    return { ok: mirror.name }\n  }\n}\n",
        ),
    ];

    fn serve() -> Result<(ProbeProject, RunningBackend, u16), Box<dyn Error>> {
        let project = ProbeProject::server_only(&Self::FILES)?;
        let (backend, port) = project.ready(&[])?;
        Ok((project, backend, port))
    }

    fn start_job(project: &ProbeProject, port: u16) -> Result<String, Box<dyn Error>> {
        let request = format!(
            "POST /jobs/slow HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {}\r\n{}: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            Self::ADMIN_KEY,
            ProbeProject::SECRET_HEADER,
            project.secret()?,
            Self::INPUT.len(),
            Self::INPUT
        );
        let answer = Self::exchange(port, &request)?;
        let (status, body) = ProbeProject::status_and_body(&answer)?;
        assert!(status.starts_with("HTTP/1.1 202"), "{answer}");
        let value: Value = serde_json::from_str(&body)?;
        Ok(value["id"].as_str().ok_or("no job id")?.to_owned())
    }

    fn exchange(port: u16, request: &str) -> Result<String, Box<dyn Error>> {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        stream.set_read_timeout(Some(Duration::from_secs(Self::ANSWER_SECONDS)))?;
        stream.write_all(request.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }

    fn jobs(project: &ProbeProject, arguments: &[&str]) -> Result<Output, Box<dyn Error>> {
        let root = project.root()?;
        let mut command = project.tool_command(&["jobs"]);
        command.args(arguments).arg(root).stdout(Stdio::piped());
        Ok(command.output()?)
    }

    fn wait_for_state(
        project: &ProbeProject,
        id: &str,
        wanted: &str,
    ) -> Result<(), Box<dyn Error>> {
        let end = std::time::Instant::now() + Duration::from_secs(Self::ANSWER_SECONDS);
        let wanted_line = format!("{id}  slow  {wanted}");
        while std::time::Instant::now() < end {
            let output = Self::jobs(project, &["list"])?;
            if Self::text(&output.stdout).contains(&wanted_line) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Err(format!("job {id} did not become {wanted}").into())
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[test]
fn jobs_list_shows_a_started_job_as_text() -> Result<(), Box<dyn Error>> {
    let (project, _backend, port) = JobsCommands::serve()?;
    let id = JobsCommands::start_job(&project, port)?;
    let output = JobsCommands::jobs(&project, &["list"])?;
    let stdout = JobsCommands::text(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout.contains(&id), "{stdout}");
    assert!(stdout.contains("slow"), "{stdout}");
    assert!(stdout.contains("running"), "{stdout}");
    assert!(!stdout.contains("secret-input-value"), "{stdout}");
    Ok(())
}

#[test]
fn jobs_list_json_gives_each_job_with_its_state() -> Result<(), Box<dyn Error>> {
    let (project, _backend, port) = JobsCommands::serve()?;
    let id = JobsCommands::start_job(&project, port)?;
    let output = JobsCommands::jobs(&project, &["list", "--json"])?;
    let stdout = JobsCommands::text(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    let list: Value = serde_json::from_str(&stdout)?;
    let first = &list.as_array().ok_or("not a list")?[0];
    assert_eq!(first["id"], Value::from(id));
    assert_eq!(first["job"], Value::from("slow"));
    assert_eq!(first["state"], Value::from("running"));
    assert!(first.get("input").is_none(), "{stdout}");
    Ok(())
}

#[test]
fn jobs_stop_stops_a_running_job() -> Result<(), Box<dyn Error>> {
    let (project, _backend, port) = JobsCommands::serve()?;
    let id = JobsCommands::start_job(&project, port)?;
    let output = JobsCommands::jobs(&project, &["stop", &id])?;
    let stdout = JobsCommands::text(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout.contains(&id), "{stdout}");
    assert!(stdout.contains("Stop sent"), "{stdout}");
    JobsCommands::wait_for_state(&project, &id, "stopped")?;
    Ok(())
}

#[test]
fn jobs_stop_with_an_unknown_id_fails_and_names_the_id() -> Result<(), Box<dyn Error>> {
    let (project, _backend, _port) = JobsCommands::serve()?;
    let output = JobsCommands::jobs(&project, &["stop", "no-such-job"])?;
    let stderr = JobsCommands::text(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains("KY2235"), "{stderr}");
    assert!(stderr.contains("no-such-job"), "{stderr}");
    Ok(())
}

#[test]
fn the_job_list_without_the_backend_secret_answers_403() -> Result<(), Box<dyn Error>> {
    let (_project, _backend, port) = JobsCommands::serve()?;
    let missing = JobsCommands::exchange(
        port,
        "GET /.yckr/jobs HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    )?;
    assert!(missing.starts_with("HTTP/1.1 403"), "{missing}");
    let wrong = JobsCommands::exchange(
        port,
        "POST /.yckr/jobs/stop HTTP/1.1\r\nHost: 127.0.0.1\r\nx-yckr-backend-secret: wrong\r\nContent-Length: 2\r\nConnection: close\r\n\r\nab",
    )?;
    assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");
    Ok(())
}

#[test]
fn jobs_list_without_a_running_server_says_how_to_start_one() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&JobsCommands::FILES)?;
    let output = JobsCommands::jobs(&project, &["list"])?;
    let stderr = JobsCommands::text(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains("No kyckr backend runs for"), "{stderr}");
    assert!(stderr.contains("yckr --k serve"), "{stderr}");
    Ok(())
}
