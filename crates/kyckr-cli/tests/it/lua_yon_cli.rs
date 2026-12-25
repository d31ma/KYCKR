use crate::coverage_project::CoverageProject;
use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

struct LuaYonProject {
    workspace: tempfile::TempDir,
}

impl LuaYonProject {
    const LUA: &'static str = "lua";
    const LUA_VERSION: &'static str = "-v";
    const FIXTURES: &'static str = "tests/fixtures";
    const STORE: &'static str = "lua-yon-store";
    const CONVERTER: &'static str = "lua-yon-converter";
    const PRODUCT_CONTROLLER: &'static str = "server/controllers/ProductController.lua";
    const CATALOG_CONTROLLER: &'static str = "server/controllers/CatalogController.lua";
    const INVOKE: [&'static str; 2] = ["handler", "invoke"];
    const TEST: &'static str = "test";
    const PROJECT_OPTION: &'static str = "--project";
    const ROUTE_OPTION: &'static str = "--route";
    const DIAGNOSTIC_FORMAT: [&'static str; 2] = ["--diagnostic-format", "json"];
    const STORE_TYPE: (&'static str, &'static str) =
        ("---@type ProductStore", "---@type MissingStore");
    const STORE_FIELD: (&'static str, &'static str) =
        ("product_store = nil", "missing_store = nil");
    const UNRESOLVED_PROVIDER: &'static str = "YC2015";
    const NEEDING_FIELD: &'static str = "  missing_store = nil,";
    const NEEDING_PLACE: &'static str = "  --> server/controllers/ProductController.lua:8:1\n";
    const PLAIN_CALL: (&'static str, &'static str) = (
        "  return {\n    active",
        "  if self.product_store == nil then\n    return nil\n  end\n  return {\n    active",
    );
    const BRANCH_REFUSED: &'static str = "error[YC1314]";
    const BRANCH_PLACE: &'static str = "  --> server/controllers/ProductController.lua:14:3\n";

    fn lua_found() -> bool {
        HandlerToolchain::checked(Self::LUA, Self::LUA_VERSION)
    }

    fn from_fixture(fixture: &str) -> Result<Self, Box<dyn Error>> {
        let workspace = tempfile::tempdir()?;
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(Self::FIXTURES)
            .join(fixture);
        CoverageProject::copy_folder(&source, workspace.path())?;
        Ok(Self { workspace })
    }

    fn invoke(&self, source: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command
            .args(Self::INVOKE)
            .arg(source)
            .arg(Self::PROJECT_OPTION)
            .arg(self.workspace.path());
        command
    }

    fn answer(&self, source: &str, route: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let output = self
            .invoke(source)
            .args([Self::ROUTE_OPTION, route])
            .output()?;
        HandlerProject::body(&output)
    }

    fn require_a_missing_store(&self) -> Result<String, Box<dyn Error>> {
        let controller = self.workspace.path().join(Self::PRODUCT_CONTROLLER);
        let (store_type, missing_type) = Self::STORE_TYPE;
        let (store_field, missing_field) = Self::STORE_FIELD;
        let needing = std::fs::read_to_string(&controller)?
            .replace(store_type, missing_type)
            .replace(store_field, missing_field);
        std::fs::write(&controller, &needing)?;
        Ok(needing)
    }

    fn branch_in_the_route_method(&self) -> Result<(), Box<dyn Error>> {
        let controller = self.workspace.path().join(Self::PRODUCT_CONTROLLER);
        let (plain, branched) = Self::PLAIN_CALL;
        let source = std::fs::read_to_string(&controller)?.replace(plain, branched);
        std::fs::write(&controller, source)?;
        Ok(())
    }

    fn test_units(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kyckr"));
        command.arg(Self::TEST).arg(self.workspace.path());
        command
    }

    fn refusal(mut command: Command) -> Result<String, Box<dyn Error>> {
        let output = command.output()?;
        assert!(!output.status.success());
        Ok(HandlerProject::text(&output.stderr))
    }

    fn span_text(report: &serde_json::Value, source: &str) -> Result<String, Box<dyn Error>> {
        let span = &report["diagnostics"][0]["spans"][0];
        let start = usize::try_from(span["start"].as_u64().ok_or("the span has no start")?)?;
        let end = usize::try_from(span["end"].as_u64().ok_or("the span has no end")?)?;
        let text = source
            .get(start..end)
            .ok_or("the span is outside the source")?;
        Ok(text.to_owned())
    }

    fn report(output: &Output) -> Result<serde_json::Value, Box<dyn Error>> {
        assert!(!output.status.success());
        Ok(serde_json::from_slice(&output.stderr)?)
    }
}

#[test]
fn a_lua_store_is_a_provider_that_runs_its_queries() -> Result<(), Box<dyn Error>> {
    if !LuaYonProject::lua_found() {
        return Ok(());
    }
    let project = LuaYonProject::from_fixture(LuaYonProject::STORE)?;
    let body = project.answer(LuaYonProject::PRODUCT_CONTROLLER, "/products")?;
    assert_eq!(
        body,
        serde_json::json!({
            "active": [{"id": 1, "status": "active"}],
            "count": 1,
            "others": [{"id": 2, "status": "retired"}],
        })
    );
    Ok(())
}

#[test]
fn a_missing_lua_provider_points_at_the_field_that_needs_it() -> Result<(), Box<dyn Error>> {
    if !LuaYonProject::lua_found() {
        return Ok(());
    }
    let project = LuaYonProject::from_fixture(LuaYonProject::STORE)?;
    let needing = project.require_a_missing_store()?;
    let output = project
        .invoke(LuaYonProject::PRODUCT_CONTROLLER)
        .args(LuaYonProject::DIAGNOSTIC_FORMAT)
        .output()?;
    let report = LuaYonProject::report(&output)?;
    assert_eq!(
        report["diagnostics"][0]["code"],
        LuaYonProject::UNRESOLVED_PROVIDER,
        "{report}"
    );
    assert_eq!(
        LuaYonProject::span_text(&report, &needing)?,
        LuaYonProject::NEEDING_FIELD,
        "{report}"
    );
    Ok(())
}

#[test]
fn a_missing_lua_provider_prints_the_line_and_the_column() -> Result<(), Box<dyn Error>> {
    if !LuaYonProject::lua_found() {
        return Ok(());
    }
    let project = LuaYonProject::from_fixture(LuaYonProject::STORE)?;
    project.require_a_missing_store()?;
    let command = project.invoke(LuaYonProject::PRODUCT_CONTROLLER);
    let refusal = LuaYonProject::refusal(command)?;
    assert!(refusal.contains(LuaYonProject::NEEDING_PLACE), "{refusal}");
    Ok(())
}

#[test]
fn a_branch_in_a_lua_route_method_is_refused_at_its_line() -> Result<(), Box<dyn Error>> {
    if !LuaYonProject::lua_found() {
        return Ok(());
    }
    let project = LuaYonProject::from_fixture(LuaYonProject::STORE)?;
    project.branch_in_the_route_method()?;
    let refusal = LuaYonProject::refusal(project.test_units())?;
    assert!(refusal.contains(LuaYonProject::BRANCH_REFUSED), "{refusal}");
    assert!(refusal.contains(LuaYonProject::BRANCH_PLACE), "{refusal}");
    Ok(())
}

#[test]
fn a_lua_converter_writes_null_for_a_missing_source() -> Result<(), Box<dyn Error>> {
    if !LuaYonProject::lua_found() {
        return Ok(());
    }
    let project = LuaYonProject::from_fixture(LuaYonProject::CONVERTER)?;
    let body = project.answer(LuaYonProject::CATALOG_CONTROLLER, "/catalog")?;
    assert_eq!(
        body,
        serde_json::json!({
            "summary": {"productId": 7, "title": "Anvil", "absent": null, "kind": "product"},
        })
    );
    Ok(())
}
