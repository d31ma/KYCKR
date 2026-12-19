#![allow(clippy::expect_used)]

use super::test_requirements::TestRequirements;
use crate::lua_source::LuaSource;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use yckr_source::shared_runtimes::SharedRuntimes;

struct LuaSocketProgram {
    folder: tempfile::TempDir,
}

impl LuaSocketProgram {
    const PRELUDE: &'static str = include_str!("preludes/prelude.lua");
    const HANDLER: &'static str = "SocketContract = { messages = {}, errors = {} }\n\nfunction SocketContract:open()\nend\n\nfunction SocketContract:message(_, value)\n  self.messages[#self.messages + 1] = value == nil and \"nil\" or YonJson.encode(value)\nend\n\nfunction SocketContract:error(_, failure)\n  self.errors[#self.errors + 1] = tostring(failure)\nend\n\nfunction SocketContract:close()\n  print(\"messages=\" .. table.concat(self.messages, \";\"))\n  print(\"errors=\" .. table.concat(self.errors, \";\"))\nend\n\nHandler = { KYCKR_FRAMES = true }\n\nfunction Handler.GET(request)\n  YonSocket.run(SocketContract, request)\nend\n";
    const SOCKET_FRAMES: (&'static str, &'static str) = ("KYCKR_SOCKET_FRAMES", "1");
    const VERSION_FLAG: &'static str = "-v";
    const DEEP_NESTING: usize = 100;

    fn new() -> Option<Self> {
        Self::available().then(|| Self {
            folder: tempfile::tempdir().expect("Lua folder"),
        })
    }

    fn available() -> bool {
        let found = Command::new(LuaSource::RUNTIME)
            .arg(Self::VERSION_FLAG)
            .output()
            .is_ok_and(|output| output.status.success());
        assert!(
            found || !TestRequirements::continuous_integration(),
            "lua is installed in CI, so this test must run there instead of skipping"
        );
        if !found {
            eprintln!("skipping: lua is unavailable");
        }
        found
    }

    fn file(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.folder.path().join(name);
        std::fs::write(&path, contents).expect("Lua file");
        path
    }

    fn run(&self, files: &[PathBuf], input: &[u8]) -> Output {
        let (name, value) = Self::SOCKET_FRAMES;
        let mut child = Command::new(LuaSource::RUNTIME)
            .args(files)
            .env(name, value)
            .current_dir(self.folder.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Lua process");
        let mut stdin = child.stdin.take().expect("the Lua input is piped");
        stdin.write_all(input).expect("Lua input");
        drop(stdin);
        child.wait_with_output().expect("Lua output")
    }

    fn frame(value: &serde_json::Value) -> Vec<u8> {
        let body = value.to_string().into_bytes();
        [format!("{:08x}", body.len()).into_bytes(), body].concat()
    }

    fn text(output: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    fn deep_message() -> String {
        format!(
            "{}{}",
            "[".repeat(Self::DEEP_NESTING),
            "]".repeat(Self::DEEP_NESTING)
        )
    }
}

#[test]
fn a_yon_lua_socket_reports_a_deep_message_and_keeps_a_null_message() {
    let Some(program) = LuaSocketProgram::new() else {
        return;
    };
    let runtime = program.file(
        "runtime.lua",
        &[SharedRuntimes::LUA_JSON, LuaSocketProgram::PRELUDE].concat(),
    );
    let handler = program.file("handler.lua", LuaSocketProgram::HANDLER);
    let frames = [
        serde_json::json!({ "request_id": "r1", "method": "GET" }),
        serde_json::json!({ "request_id": "r1", "kind": "message", "body": { "data": LuaSocketProgram::deep_message() } }),
        serde_json::json!({ "request_id": "r1", "kind": "message", "body": { "data": "null" } }),
        serde_json::json!({ "request_id": "r1", "kind": "message", "body": { "data": "[1,null,2]" } }),
    ]
    .iter()
    .flat_map(LuaSocketProgram::frame)
    .collect::<Vec<u8>>();
    let output = program.run(&[runtime, handler], &frames);
    let text = LuaSocketProgram::text(&output);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("messages=nil;[1,null,2]"), "{text}");
    assert!(
        text.contains(
            "errors=The socket message is not valid JSON, or it is nested more than 64 levels deep"
        ),
        "{text}"
    );
}
