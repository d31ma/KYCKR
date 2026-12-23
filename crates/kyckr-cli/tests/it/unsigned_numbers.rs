#![allow(clippy::expect_used)]

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct GoCounters {
    project: tempfile::TempDir,
}

impl GoCounters {
    const CONTROLLER: &'static str = "server/controllers/CountersController.go";
    const PART_MODEL: &'static str = "type Part struct {\n\tCount uint8 `json:\"count\"`\n}\n";
    const COUNTER_MODEL: &'static str = r#"type Counter struct {
	Small  *uint64  `json:"small,omitempty"`
	Plain  uint     `json:"plain,omitempty"`
	Tiny   uint8    `json:"tiny,omitempty"`
	Short  uint16   `json:"short,omitempty"`
	Middle uint32   `json:"middle,omitempty"`
	Signed int64    `json:"signed,omitempty"`
	Narrow int8     `json:"narrow,omitempty"`
	Part   *Part    `json:"part,omitempty"`
	Parts  []Part   `json:"parts,omitempty"`
	Limits []uint32 `json:"limits,omitempty"`
}
"#;
    const SOURCE: &'static str = r#"// @RequestRoute("/api/counters")
// @Public
type CountersController struct{}

// @PostRoute
func (controller *CountersController) PostCounter(
	// @FromBody
	counter Counter,
) Counter {
	return counter
}

// @GetRoute("/{id}")
func (controller *CountersController) GetCounter(
	// @FromPath
	id uint64,
) map[string]uint64 {
	return map[string]uint64{"id": id}
}

// @GetRoute
func (controller *CountersController) GetCounters(
	// @FromQuery
	size uint64,
	// @FromQuery
	tiny *uint8,
	// @FromQuery
	signed *int64,
	// @FromQuery
	step []uint16,
	// @FromHeader("x-limit")
	limit *uint32,
) map[string]any {
	return map[string]any{"size": size, "tiny": tiny, "signed": signed, "step": step, "limit": limit}
}
"#;

    fn new() -> Self {
        let project = tempfile::tempdir().expect("project");
        Self::write(project.path(), "server/models/Part.go", Self::PART_MODEL);
        Self::write(
            project.path(),
            "server/models/Counter.go",
            Self::COUNTER_MODEL,
        );
        Self::write(project.path(), Self::CONTROLLER, Self::SOURCE);
        Self { project }
    }

    fn write(project: &Path, relative: &str, contents: &str) {
        let path: PathBuf = project.join(relative);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture folder");
        fs::write(path, contents).expect("fixture source");
    }

    fn invoke(&self, arguments: &[&str]) -> (u64, Value) {
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .args(["handler", "invoke", Self::CONTROLLER, "--project"])
            .arg(self.project.path())
            .args(arguments)
            .output()
            .expect("the kyckr process should start");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let response: Value = serde_json::from_slice(&output.stdout).expect("response JSON");
        let data = response["body"]["data"].as_str().expect("body data");
        (
            response["status"].as_u64().expect("status"),
            serde_json::from_str(data).expect("JSON body"),
        )
    }

    fn post(&self, body: &str) -> (u64, Value) {
        self.invoke(&[
            "--route",
            "/api/counters",
            "--method",
            "post",
            "--body",
            body,
        ])
    }

    fn get(&self, target: &str) -> (u64, Value) {
        self.invoke(&["--target", target, "--method", "get"])
    }

    fn assert_body_refused(&self, body: &str, field: &str, range: &str) {
        let error = format!(
            "The request body does not fit: '{field}' must be a whole number from {range}."
        );
        assert_eq!(
            self.post(body),
            (400, json!({"error": error, "part": "body", "field": ""})),
            "{body}"
        );
    }

    fn assert_text_refused(&self, target: &str, (part, field): (&str, &str), rule: &str) {
        let (status, refusal) = self.get(target);
        assert_eq!(status, 400, "{target}: {refusal}");
        assert_eq!(refusal["part"], part, "{target}: {refusal}");
        assert_eq!(refusal["field"], field, "{target}: {refusal}");
        let error = refusal["error"].as_str().expect("error text");
        assert!(error.ends_with(rule), "{target}: {error}");
    }
}

#[test]
fn a_negative_number_in_an_unsigned_go_body_field_is_refused() {
    let counters = GoCounters::new();
    for (body, field, range) in [
        (r#"{"small":-1}"#, "body.small", "0 to 18446744073709551615"),
        (r#"{"plain":-1}"#, "body.plain", "0 to 18446744073709551615"),
        (r#"{"tiny":-1}"#, "body.tiny", "0 to 255"),
        (r#"{"short":-1}"#, "body.short", "0 to 65535"),
        (r#"{"middle":-1}"#, "body.middle", "0 to 4294967295"),
        (r#"{"part":{"count":-1}}"#, "body.part.count", "0 to 255"),
        (
            r#"{"parts":[{"count":1},{"count":-1}]}"#,
            "body.parts[1].count",
            "0 to 255",
        ),
        (r#"{"limits":[1,-1]}"#, "body.limits[1]", "0 to 4294967295"),
    ] {
        counters.assert_body_refused(body, field, range);
    }
}

#[test]
fn a_number_past_the_width_of_a_go_body_field_is_refused() {
    let counters = GoCounters::new();
    for (body, field, range) in [
        (r#"{"tiny":256}"#, "body.tiny", "0 to 255"),
        (r#"{"short":65536}"#, "body.short", "0 to 65535"),
        (r#"{"middle":4294967296}"#, "body.middle", "0 to 4294967295"),
        (r#"{"narrow":-129}"#, "body.narrow", "-128 to 127"),
        (
            r#"{"signed":9223372036854775808}"#,
            "body.signed",
            "-9223372036854775808 to 9223372036854775807",
        ),
    ] {
        counters.assert_body_refused(body, field, range);
    }
}

#[test]
fn a_body_number_that_is_no_whole_number_keeps_its_answer() {
    let counters = GoCounters::new();
    for number in ["-0", "-1.5", "1.5", "\"5\""] {
        let (status, refusal) = counters.post(&format!("{{\"plain\":{number}}}"));
        assert_eq!(status, 400, "{number}: {refusal}");
        assert_eq!(
            refusal["error"], "The request body does not fit: 'body.plain' must be a whole number.",
            "{number}"
        );
    }
}

#[test]
fn a_body_number_past_every_whole_type_names_the_range_of_its_field() {
    let counters = GoCounters::new();
    let (status, refusal) = counters.post("{\"plain\":18446744073709551616}");
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "The request body does not fit: 'body.plain' must be a whole number from 0 to 18446744073709551615."
    );
}

#[test]
fn a_go_body_that_fits_reaches_the_handler_unchanged() {
    let counters = GoCounters::new();
    let body = json!({
        "small": 18_446_744_073_709_551_615_u64,
        "plain": 1,
        "tiny": 255,
        "short": 65535,
        "middle": 4_294_967_295_u32,
        "signed": -1,
        "narrow": -128,
        "part": {"count": 255},
        "parts": [{"count": 0}],
        "limits": [0, 7],
    });
    assert_eq!(counters.post(&body.to_string()), (200, body));
}

#[test]
fn a_path_query_or_header_number_outside_its_unsigned_go_type_is_refused() {
    let counters = GoCounters::new();
    let widest = "must be a whole number from 0 to 18446744073709551615.";
    let base = "/api/counters";
    counters.assert_text_refused(&format!("{base}/-1"), ("path", "id"), widest);
    counters.assert_text_refused(&format!("{base}?size=-1"), ("query", "size"), widest);
    counters.assert_text_refused(
        &format!("{base}?size=18446744073709551616"),
        ("query", "size"),
        widest,
    );
    counters.assert_text_refused(
        &format!("{base}?size=1&tiny=256"),
        ("query", "tiny"),
        "must be a whole number from 0 to 255.",
    );
    counters.assert_text_refused(
        &format!("{base}?size=1&step=3&step=-1"),
        ("query", "step"),
        "must be a whole number from 0 to 65535.",
    );
    counters.assert_text_refused(
        &format!("{base}?size=-1.5"),
        ("query", "size"),
        "must be a whole number.",
    );
    let (status, refusal) =
        counters.invoke(&["--target", "/api/counters?size=1", "--header", "x-limit=-1"]);
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "The header value 'x-limit' must be a whole number from 0 to 4294967295."
    );
}

#[test]
fn a_path_query_or_header_number_that_fits_reaches_the_go_handler() {
    let counters = GoCounters::new();
    assert_eq!(
        counters.get("/api/counters/18446744073709551615"),
        (200, json!({"id": 18_446_744_073_709_551_615_u64}))
    );
    assert_eq!(
        counters.get("/api/counters?size=-0&tiny=255&signed=-1&step=1&step=65535"),
        (
            200,
            json!({"size": 0, "tiny": 255, "signed": -1, "step": [1, 65535], "limit": null})
        )
    );
}
