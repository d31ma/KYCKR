use crate::backend_support::{BackendProject, TestResult};
use crate::fake_programs::FakePrograms;
use std::error::Error;

struct CompileLimit;

impl CompileLimit {
    const CONTROLLER_PATH: &'static str = "server/controllers/SlowController.go";
    const CONTROLLER: &'static str = "// @RequestRoute(\"/slow\")\n// @Public\ntype SlowController struct{}\n\n// @GetRoute\nfunc (controller *SlowController) GetSlow() string {\n\treturn \"done\"\n}\n";
    const ONE_SECOND: &'static str = r#"{"format": 1, "handlers": {"compileSeconds": 1}}"#;
    const WITHOUT_FORMAT: &'static str = r#"{"handlers": {"compileSeconds": 1}}"#;

    fn refusal(user_config: &str) -> Result<String, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(Self::CONTROLLER_PATH, Self::CONTROLLER)?;
        project.write_user_config(user_config)?;
        let programs = FakePrograms::new()?;
        programs.write(FakePrograms::GO, FakePrograms::SLOW_GO)?;
        let mut command = project.tool_command(&["handler", "invoke", Self::CONTROLLER_PATH]);
        command.args(["--route", "/slow", "--project"]);
        command.arg(project.root()?);
        programs.put_first_on_path(&mut command)?;
        let output = command.output()?;
        assert!(!output.status.success(), "{output:?}");
        Ok(String::from_utf8(output.stderr)?)
    }
}

#[test]
fn the_user_config_sets_the_compile_limit() -> TestResult {
    let refusal = CompileLimit::refusal(CompileLimit::ONE_SECOND)?;
    assert!(
        refusal.contains("exceeded its 1000 millisecond deadline"),
        "{refusal}"
    );
    Ok(())
}

#[test]
fn a_user_config_without_its_format_is_refused() -> TestResult {
    let refusal = CompileLimit::refusal(CompileLimit::WITHOUT_FORMAT)?;
    assert!(refusal.contains("YC1504"), "{refusal}");
    assert!(refusal.contains("missing field `format`"), "{refusal}");
    Ok(())
}
