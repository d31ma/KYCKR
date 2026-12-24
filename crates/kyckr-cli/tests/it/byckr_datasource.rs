#![allow(clippy::expect_used)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

struct ByckrProject {
    workspace: tempfile::TempDir,
}

impl ByckrProject {
    const HANDLER_TIMEOUT_MS: &'static str = "60000";
    const WINDOWS_SLOW_WRITE_TIMEOUT_MS: &'static str = "240000";
    const SLOW_WRITE_STORE_TIMEOUT_MS: u64 = 30_000;
    const GO_FILES: [(&'static str, &'static str); 5] = [
        (
            "server/models/Event.go",
            "type Event struct {\n\tID    string `json:\"id,omitempty\"`\n\tKind  string `json:\"kind\"`\n\tCount int    `json:\"count\"`\n}\n",
        ),
        (
            "server/models/Job.go",
            "type Job struct {\n\tApp string `json:\"app\"`\n}\n",
        ),
        (
            "server/models/Report.go",
            "type Report struct {\n\tFound   Event `json:\"found\"`\n\tPatched Event `json:\"patched\"`\n\tScrolled int `json:\"scrolled\"`\n\tPages int `json:\"pages\"`\n\tJob Job `json:\"job\"`\n\tGone bool `json:\"gone\"`\n\tDropped bool `json:\"dropped\"`\n\tExists bool `json:\"exists\"`\n}\n",
        ),
        (
            "server/services/EventService.go",
            r#"// @Service
type EventService struct {
	// @Needs
	dataSource DataSource
}

func (service *EventService) Seed(count int) (string, error) {
	if err := service.dataSource.CreateCollection("hd-events"); err != nil {
		return "", err
	}
	first := ""
	for index := 0; index < count; index++ {
		id, err := service.dataSource.Insert("hd-events", Event{Kind: "deploy", Count: index})
		if err != nil {
			return "", err
		}
		if first == "" {
			first = id
		}
	}
	return first, nil
}

func (service *EventService) ReadAndPatch(id string, report *Report) error {
	if _, err := service.dataSource.FindById("hd-events", id, &report.Found); err != nil {
		return err
	}
	_, err := service.dataSource.Patch("hd-events", id, map[string]any{"count": 99}, &report.Patched)
	return err
}

func (service *EventService) ScrollAll(report *Report) error {
	cursor := ""
	for {
		window, err := service.dataSource.Scroll("hd-events", map[string]any{"kind": "deploy"}, cursor, 5)
		if err != nil {
			return err
		}
		events := []Event{}
		if err := window.Decode(&events); err != nil {
			return err
		}
		report.Scrolled += len(events)
		report.Pages++
		cursor = window.NextCursor
		if cursor == "" {
			return nil
		}
	}
}

func (service *EventService) RunQueue(report *Report) error {
	if _, err := service.dataSource.Publish("app.render", Job{App: "web"}, "render:web"); err != nil {
		return err
	}
	deliveries, err := service.dataSource.Claim("app.render", "renderers", 5, 30000)
	if err != nil || len(deliveries) != 1 {
		return err
	}
	if err := deliveries[0].Decode(&report.Job); err != nil {
		return err
	}
	return service.dataSource.Ack("app.render", "renderers", deliveries[0])
}

func (service *EventService) CleanUp(id string, report *Report) error {
	if _, err := service.dataSource.DeleteById("hd-events", id); err != nil {
		return err
	}
	found, err := service.dataSource.FindById("hd-events", id, nil)
	if err != nil {
		return err
	}
	report.Gone = !found
	if report.Dropped, err = service.dataSource.DropCollection("hd-events"); err != nil {
		return err
	}
	report.Exists, err = service.dataSource.CollectionExists("hd-events")
	return err
}
"#,
        ),
        (
            "server/controllers/EventsController.go",
            r#"// @RequestRoute("/events")
// @Public
type EventsController struct {
	// @Needs
	events *EventService
}

// @GetRoute
func (controller *EventsController) GetEvents() (Report, error) {
	report := Report{}
	id, err := controller.events.Seed(12)
	if err != nil {
		return report, err
	}
	if err := controller.events.ReadAndPatch(id, &report); err != nil {
		return report, err
	}
	if err := controller.events.ScrollAll(&report); err != nil {
		return report, err
	}
	if err := controller.events.RunQueue(&report); err != nil {
		return report, err
	}
	return report, controller.events.CleanUp(id, &report)
}
"#,
        ),
    ];

    const PYTHON_FILES: [(&'static str, &'static str); 2] = [
        (
            "server/services/EventService.py",
            r#"from typing import Annotated

@service
class EventService:
    data_source: Annotated[DataSource, needs]

    def exercise(self) -> dict[str, object]:
        self.data_source.create_collection("hd-events")
        saved = [self.data_source.insert("hd-events", {"kind": "deploy", "count": index}) for index in range(12)]
        first = saved[0]["id"]
        found = self.data_source.find_by_id("hd-events", first)
        patched = self.data_source.patch("hd-events", first, {"count": 99})
        scrolled, pages, cursor = 0, 0, None
        while True:
            window = self.data_source.scroll("hd-events", {"kind": "deploy"}, cursor, 5)
            scrolled += len(window["content"])
            pages += 1
            cursor = window["nextCursor"]
            if cursor is None:
                break
        self.data_source.publish("app.render", {"app": "web"}, "render:web")
        delivery = self.data_source.claim("app.render", "renderers", 5, 30000)[0]
        self.data_source.ack("app.render", "renderers", delivery)
        self.data_source.delete_by_id("hd-events", first)
        gone = self.data_source.find_by_id("hd-events", first) is None
        dropped = self.data_source.drop_collection("hd-events")
        exists = self.data_source.collection_exists("hd-events")
        return {"found": found, "patched": patched, "scrolled": scrolled, "pages": pages,
                "job": delivery["payload"], "gone": gone, "dropped": dropped, "exists": exists}
"#,
        ),
        (
            "server/controllers/EventsController.py",
            r#"from typing import Annotated

@request_route("/events")
@public
class EventsController:
    events: Annotated[EventService, needs]

    @get_route
    def get_events(self) -> dict[str, object]:
        return self.events.exercise()
"#,
        ),
    ];

    const BUSY_PYTHON_FILES: [(&'static str, &'static str); 1] = [(
        "server/controllers/EventsController.py",
        r#"from typing import Annotated

@request_route("/events")
@public
class EventsController:
    data_source: Annotated[DataSource, needs]

    @get_route
    def get_events(self) -> dict[str, object]:
        return {"exists": self.data_source.collection_exists("hd-events")}
"#,
    )];

    fn new(files: &[(&str, &str)]) -> Self {
        Self::with_datasource(files, &serde_json::json!({}))
    }

    fn with_slow_writes(files: &[(&str, &str)]) -> Self {
        let longer = serde_json::json!({"timeout": Self::SLOW_WRITE_STORE_TIMEOUT_MS});
        Self::with_datasource(files, &longer)
    }

    fn with_datasource(files: &[(&str, &str)], extra: &serde_json::Value) -> Self {
        let workspace = tempfile::tempdir().expect("workspace");
        let root = workspace.path().join("byckr-root");
        std::fs::create_dir_all(&root).expect("BYCKR root");
        let root = std::fs::canonicalize(&root).expect("canonical BYCKR root");
        let url = root.display().to_string().replace('\\', "/");
        let url = url.strip_prefix("//?/").unwrap_or(&url);
        let mut datasource = serde_json::json!(
            {"driver": "byckr", "url": url}
        );
        for (key, value) in extra.as_object().expect("datasource settings") {
            datasource[key] = value.clone();
        }
        let settings = serde_json::json!({ "datasource": datasource });
        let project = workspace.path().join("project");
        Self::write(
            &project.join("server/application.json"),
            &settings.to_string(),
        );
        for (path, source) in files {
            Self::write(&project.join(path), source);
        }
        Self { workspace }
    }

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, contents).expect("fixture");
    }

    fn root(&self) -> PathBuf {
        std::fs::canonicalize(self.workspace.path().join("byckr-root")).expect("BYCKR root")
    }

    fn hold_root(&self) -> Child {
        let mut holder = Command::new(kyckr::StorageProgram::name())
            .args(["exec", "--loop", "--root"])
            .arg(self.root())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("second byckr loop");
        let request = r#"{"op":"createCollection","collection":"hd-events"}"#;
        writeln!(holder.stdin.as_mut().expect("input"), "{request}").expect("request");
        let mut answer = String::new();
        BufReader::new(holder.stdout.as_mut().expect("output"))
            .read_line(&mut answer)
            .expect("answer");
        assert!(answer.contains(r#""ok":true"#), "{answer}");
        holder
    }

    fn invoke(&self, controller: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["handler", "invoke", controller])
            .arg("--project")
            .arg(self.project())
            .args(["--route", "/events", "--method", "GET"])
            .args(["--timeout-ms", Self::timeout_ms()])
            .args([
                "--python-runtime",
                if cfg!(windows) { "python" } else { "python3" },
            ])
            .output()
            .expect("ty handler invoke")
    }

    fn invoke_without_storage_program(&self, controller: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["handler", "invoke", controller])
            .arg("--project")
            .arg(self.project())
            .args(["--route", "/events", "--method", "GET"])
            .args(["--timeout-ms", Self::timeout_ms()])
            .args([
                "--python-runtime",
                if cfg!(windows) { "python" } else { "python3" },
            ])
            .env("PATH", Self::path_without_storage_program())
            .output()
            .expect("kyckr handler invoke")
    }

    fn path_without_storage_program() -> std::ffi::OsString {
        let paths = std::env::var_os("PATH").unwrap_or_default();
        let kept: Vec<PathBuf> = std::env::split_paths(&paths)
            .filter(|folder| !Self::holds_storage_program(folder))
            .collect();
        std::env::join_paths(kept).expect("PATH")
    }

    fn holds_storage_program(folder: &Path) -> bool {
        ["byckr", "fylo", "byckr.exe", "fylo.exe"]
            .iter()
            .any(|name| folder.join(name).exists())
    }

    fn project(&self) -> PathBuf {
        self.workspace.path().join("project")
    }

    fn report(&self, controller: &str) -> serde_json::Value {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .args(["handler", "invoke", controller])
            .arg("--project")
            .arg(self.project())
            .args([
                "--route",
                "/events",
                "--method",
                "GET",
                "--timeout-ms",
                Self::timeout_ms(),
            ]);
        let extension = Path::new(controller).extension();
        if extension.is_some_and(|extension| extension.eq_ignore_ascii_case("py")) {
            command.args([
                "--python-runtime",
                if cfg!(windows) { "python" } else { "python3" },
            ]);
        }
        let output = command.output().expect("ty handler invoke");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let response: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("handler response");
        assert_eq!(response["status"], 200, "{response}");
        let body = response["body"]["data"].as_str().expect("JSON body");
        serde_json::from_str(body).expect("report JSON")
    }

    fn timeout_ms() -> &'static str {
        if cfg!(windows) {
            Self::WINDOWS_SLOW_WRITE_TIMEOUT_MS
        } else {
            Self::HANDLER_TIMEOUT_MS
        }
    }

    fn available(program: &str) -> bool {
        let found = Command::new(program)
            .arg(if program == "go" {
                "version"
            } else {
                "--version"
            })
            .output()
            .is_ok_and(|output| output.status.success());
        if !found {
            assert!(
                !crate::test_requirements::TestRequirements::storage(),
                "{program} is required on this runner"
            );
        }
        found
    }

    fn assert_report(report: &serde_json::Value) {
        assert_eq!(report["found"]["kind"], "deploy", "{report}");
        assert_eq!(report["found"]["count"], 0, "{report}");
        assert_eq!(report["patched"]["count"], 99, "{report}");
        assert_eq!(report["patched"]["id"], report["found"]["id"], "{report}");
        assert_eq!(report["scrolled"], 12, "{report}");
        assert_eq!(report["pages"], 3, "{report}");
        assert_eq!(report["job"], serde_json::json!({"app": "web"}), "{report}");
        assert_eq!(report["gone"], true, "{report}");
        assert_eq!(report["dropped"], true, "{report}");
        assert_eq!(report["exists"], false, "{report}");
    }
}

#[test]
fn go_services_use_every_byckr_operation_with_typed_models() {
    if !ByckrProject::available(kyckr::StorageProgram::name()) || !ByckrProject::available("go") {
        return;
    }
    let project = ByckrProject::with_slow_writes(&ByckrProject::GO_FILES);
    let report = project.report("server/controllers/EventsController.go");
    ByckrProject::assert_report(&report);
}

#[test]
fn python_services_use_every_byckr_operation() {
    if !ByckrProject::available(kyckr::StorageProgram::name())
        || !ByckrProject::available("python3")
    {
        return;
    }
    let project = ByckrProject::with_slow_writes(&ByckrProject::PYTHON_FILES);
    let report = project.report("server/controllers/EventsController.py");
    ByckrProject::assert_report(&report);
}

#[test]
fn a_root_held_by_another_byckr_loop_is_logged_with_its_byckr_code() {
    if !ByckrProject::available(kyckr::StorageProgram::name())
        || !ByckrProject::available("python3")
    {
        return;
    }
    let project = ByckrProject::new(&ByckrProject::BUSY_PYTHON_FILES);
    let mut holder = project.hold_root();
    let output = project.invoke("server/controllers/EventsController.py");
    holder.kill().expect("stop second byckr loop");
    holder.wait().expect("reap second byckr loop");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let event = r#"{"diagnostics":[{"code":"KY2160","message":"BYCKR operation failed (EROOTLOCKED)."}],"event":"handler.storage_failed","#;
    assert!(stderr.contains(event), "{stderr}");
    assert!(!stdout.contains("EROOTLOCKED"), "{stdout}");
    assert!(!stdout.contains(r#""status":200"#), "{stdout}");
}

#[test]
fn a_missing_storage_program_is_reported_as_byckr() {
    let project = ByckrProject::new(&ByckrProject::PYTHON_FILES);
    let output = project.invoke_without_storage_program("server/controllers/EventsController.py");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        printed.contains("The byckr program is not on PATH"),
        "{printed}"
    );
}
