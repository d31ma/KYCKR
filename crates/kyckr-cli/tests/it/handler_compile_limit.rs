use crate::backend_support::{BackendProject, TestResult};
use crate::fake_programs::FakePrograms;
use std::error::Error;

struct CompileLimit {
    controller_path: &'static str,
    controller: &'static str,
    program: &'static str,
    script: &'static str,
}

impl CompileLimit {
    const GO: Self = Self {
        controller_path: "server/controllers/SlowController.go",
        controller: "// @RequestRoute(\"/slow\")\n// @Public\ntype SlowController struct{}\n\n// @GetRoute\nfunc (controller *SlowController) GetSlow() string {\n\treturn \"done\"\n}\n",
        program: FakePrograms::GO,
        script: FakePrograms::SLOW_GO,
    };
    const CSHARP: Self = Self {
        controller_path: "server/controllers/SlowController.cs",
        controller: "[RequestRoute(\"/slow\")]\n[Public]\nsealed class SlowController {\n    [GetRoute]\n    public object Get() => new { };\n}\n",
        program: FakePrograms::DOTNET,
        script: FakePrograms::FAILING_DOTNET_BUILD,
    };
    const ONE_SECOND: &'static str = r#"{"format": 1, "handlers": {"compileSeconds": 1}}"#;
    const WITHOUT_FORMAT: &'static str = r#"{"handlers": {"compileSeconds": 1}}"#;

    fn refusal(&self, user_config: &str) -> Result<String, Box<dyn Error>> {
        let project = BackendProject::new()?;
        project.write(self.controller_path, self.controller)?;
        project.write_user_config(user_config)?;
        let programs = FakePrograms::new()?;
        programs.write(self.program, self.script)?;
        let mut command = project.tool_command(&["handler", "invoke", self.controller_path]);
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
    let refusal = CompileLimit::GO.refusal(CompileLimit::ONE_SECOND)?;
    assert!(
        refusal.contains("exceeded its 1000 millisecond deadline"),
        "{refusal}"
    );
    Ok(())
}

#[test]
fn a_user_config_without_its_format_is_refused() -> TestResult {
    let refusal = CompileLimit::GO.refusal(CompileLimit::WITHOUT_FORMAT)?;
    assert!(refusal.contains("YC1504"), "{refusal}");
    assert!(refusal.contains("missing field `format`"), "{refusal}");
    Ok(())
}

#[test]
fn a_csharp_compile_refuses_a_user_config_without_its_format() -> TestResult {
    let refusal = CompileLimit::CSHARP.refusal(CompileLimit::WITHOUT_FORMAT)?;
    assert!(refusal.contains("YC1504"), "{refusal}");
    assert!(refusal.contains("missing field `format`"), "{refusal}");
    Ok(())
}
