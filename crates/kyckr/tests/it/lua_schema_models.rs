#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use std::path::Path;

struct LuaSchemaModels;

impl LuaSchemaModels {
    const DESCRIBED_MODEL: &'static str = "-- @Checked\n-- @Description(\"An order line the shop accepts\")\n---@class OrderInput\nOrderInput = {\n  -- @Required\n  ---@type string\n  name = nil,\n}\n";
    const DESCRIBED_CONTROLLER: &'static str = "-- @RequestRoute(\"/described\")\n-- @Public\n---@class DescribedController\nDescribedController = {}\n\n---@return table\n-- @GetRoute\nfunction DescribedController:get_described()\n  return { description = Behaviors.records.OrderInput.description }\nend\n";

    fn lua_available() -> bool {
        let found = crate::support::program_probe::ProgramProbe::answers("lua", "-v");
        if !crate::support::toolchain::Toolchain::checked("lua", found) {
            eprintln!("skipping: lua is unavailable");
        }
        found
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }

    fn answer(response: &str) -> serde_json::Value {
        let (head, body) = response
            .split_once("\r\n\r\n")
            .unwrap_or_else(|| panic!("{response}"));
        assert!(head.starts_with("HTTP/1.1 200 OK"), "{response}");
        serde_json::from_str(body).unwrap_or_else(|_| panic!("JSON answer: {response}"))
    }
}

#[tokio::test]
async fn a_lua_model_description_reaches_the_behavior_records() {
    if !LuaSchemaModels::lua_available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    LuaSchemaModels::write(
        root.path(),
        "server/models/OrderInput.lua",
        LuaSchemaModels::DESCRIBED_MODEL,
    );
    LuaSchemaModels::write(
        root.path(),
        "server/controllers/DescribedController.lua",
        LuaSchemaModels::DESCRIBED_CONTROLLER,
    );
    let answers = JsonHttp::get_all(root.path(), &["/described"]).await;
    assert_eq!(
        LuaSchemaModels::answer(&answers[0]),
        serde_json::json!({"description": "An order line the shop accepts"})
    );
}
