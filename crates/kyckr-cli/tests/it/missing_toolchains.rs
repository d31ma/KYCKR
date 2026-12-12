use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::served_project::ProbeProject;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct MissingToolchains;

impl MissingToolchains {
    const PATH: &'static str = "PATH";
    const DOCTOR: &'static str = "doctor";
    const MISSING_TOOL: &'static str = "KY2112";
    const GO_FILES: [(&'static str, &'static str); 2] = [
        (
            "server/controllers/HelloController.go",
            "// @RequestRoute(\"/hello\")\n// @Public\ntype HelloController struct{}\n\n// @GetRoute\nfunc (controller *HelloController) Get() any {\n\treturn map[string]any{}\n}\n",
        ),
        (
            "middleware.go",
            "import \"net/http\"\n\ntype Middleware struct{}\n\nfunc (Middleware) After(request *http.Request) *http.Response {\n\treturn nil\n}\n",
        ),
    ];
    const GO_MISSING: &'static str = "Required Yon Go compiler 'go' was not found.";
    const GO_HINT: &'static str = "Install Go 1.27 or newer before starting Tachyon.";
    const GO_DOCTOR_LINE: &'static str = "missing   Yon Go compiler 'go'  go  not on PATH";
    const CPP_DOCTOR_LINE: &'static str =
        "missing   Yon C++ compiler 'clang++'  clang++  not on PATH";
    const ROUTES: [(&'static str, &'static str, &'static str, &'static str); 5] = [
        (
            "server/controllers/HelloController.rs",
            "#[RequestRoute(\"/hello\")]\n#[Public]\nstruct HelloController {}\nimpl HelloController {\n    fn new() -> Self { Self {} }\n    #[GetRoute]\n    fn get(&self) -> String {\n        String::from(\"ok\")\n    }\n}\n",
            "Required Yon Rust build tool 'cargo' was not found.",
            "Install Rust before starting Tachyon.",
        ),
        (
            "server/controllers/HelloController.kt",
            "@RequestRoute(\"/hello\")\n@Public\nclass HelloController {\n    @GetRoute\n    fun get(): Any? = mapOf<String, Any?>()\n}\n",
            "Required Yon Kotlin compiler 'kotlinc' was not found.",
            "Install the Kotlin compiler before starting Tachyon.",
        ),
        (
            "server/controllers/HelloController.dart",
            "@RequestRoute(\"/hello\")\n@Public\nclass HelloController {\n  @GetRoute\n  Object? get() => {'ok': true};\n}\n",
            "Required Yon Dart compiler 'dart' was not found.",
            "Install the Dart SDK before starting Tachyon.",
        ),
        (
            "server/controllers/HelloController.cs",
            "[RequestRoute(\"/hello\")]\n[Public]\nsealed class HelloController {\n    [GetRoute]\n    public object Get() => new { };\n}\n",
            "Required Yon C# runtime 'dotnet' was not found.",
            "Install the .NET SDK and Microsoft.NETCore.App runtime.",
        ),
        (
            "server/controllers/HelloController.hpp",
            "class [[RequestRoute(\"/hello\")]] [[Public]] HelloController {\npublic:\n    [[GetRoute]]\n    bool getHello() { return true; }\n};\n",
            "Required Yon C++ compiler 'clang++' was not found.",
            "Install clang++ with C++20 support",
        ),
    ];
    const CPP_ROUTE: usize = 4;
    const NODE: &'static str = "node";
    const BUN: &'static str = "bun";
    const VERSION_FLAG: &'static str = "--version";
    const SHIM_MODE: u32 = 0o755;
    const WORKER_PATH: &'static str = "server/workers/probe.js";
    const WORKER: &'static str =
        "export class Handler {\n  static GET() {\n    return { ran: true }\n  }\n}\n";
    const JAVASCRIPT_RUNTIME: &'static str = "YON_JAVASCRIPT_RUNTIME";
    const RAN: &'static str = "ran";

    fn refusal_with_an_empty_path(project: &ProbeProject) -> Result<String, Box<dyn Error>> {
        let empty = tempfile::tempdir()?;
        let mut command = project.command(&[]);
        command.env(Self::PATH, empty.path());
        ProbeProject::refusal(command)
    }

    fn doctor_with_an_empty_path(root: &Path) -> Result<(bool, String), Box<dyn Error>> {
        let empty = tempfile::tempdir()?;
        let output = Command::new(env!("CARGO_BIN_EXE_kyckr"))
            .arg(Self::DOCTOR)
            .arg(root)
            .env(Self::PATH, empty.path())
            .output()?;
        Ok((output.status.success(), Self::printed(&output)))
    }

    fn printed(output: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    fn node_on_the_path() -> Option<PathBuf> {
        let paths = std::env::var_os(Self::PATH).unwrap_or_default();
        std::env::split_paths(&paths)
            .map(|folder| folder.join(Self::NODE))
            .find(|candidate| candidate.is_file())
    }

    fn folder_with_only_bun(node: &Path) -> Result<tempfile::TempDir, Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir()?;
        let bun = folder.path().join(Self::BUN);
        std::fs::write(
            &bun,
            format!("#!/bin/sh\nexec '{}' \"$@\"\n", node.display()),
        )?;
        std::fs::set_permissions(&bun, std::fs::Permissions::from_mode(Self::SHIM_MODE))?;
        Ok(folder)
    }

    fn refuses_without_its_compiler(route: (&str, &str, &str, &str)) -> Result<(), Box<dyn Error>> {
        let (path, source, message, hint) = route;
        let project = ProbeProject::server_only(&[(path, source)])?;
        let refusal = Self::refusal_with_an_empty_path(&project)?;
        assert!(refusal.starts_with(ProbeProject::EXIT_ONE), "{refusal}");
        assert!(refusal.contains(Self::MISSING_TOOL), "{refusal}");
        assert!(refusal.contains(message), "{refusal}");
        assert!(refusal.contains(hint), "{refusal}");
        Ok(())
    }
}

fn fails_with_the_missing_toolchain_error(
    route: (&'static str, &'static str, &'static str, &'static str),
) {
    MissingToolchains::refuses_without_its_compiler(route)
        .unwrap_or_else(|error| panic!("{}: {error}", route.0));
}

one_test_per_case!(
    compiled_handlers_without_their_compiler,
    fails_with_the_missing_toolchain_error,
    all MissingToolchains::ROUTES,
    [
        rust => MissingToolchains::ROUTES[0],
        kotlin => MissingToolchains::ROUTES[1],
        dart => MissingToolchains::ROUTES[2],
        csharp => MissingToolchains::ROUTES[3],
        cpp => MissingToolchains::ROUTES[4],
    ]
);

#[test]
fn go_handlers_without_go_fail_with_the_missing_toolchain_error() -> Result<(), Box<dyn Error>> {
    let project = ProbeProject::server_only(&MissingToolchains::GO_FILES)?;
    let refusal = MissingToolchains::refusal_with_an_empty_path(&project)?;
    assert!(refusal.starts_with(ProbeProject::EXIT_ONE), "{refusal}");
    assert!(
        refusal.contains(MissingToolchains::MISSING_TOOL),
        "{refusal}"
    );
    assert!(refusal.contains(MissingToolchains::GO_MISSING), "{refusal}");
    assert!(refusal.contains(MissingToolchains::GO_HINT), "{refusal}");
    let (doctor_ready, doctor) = MissingToolchains::doctor_with_an_empty_path(&project.root()?)?;
    assert!(!doctor_ready, "{doctor}");
    assert!(
        doctor.contains(MissingToolchains::GO_DOCTOR_LINE),
        "{doctor}"
    );
    Ok(())
}

#[test]
fn doctor_names_clang_for_a_cpp_controller() -> Result<(), Box<dyn Error>> {
    let (path, source, _message, _hint) = MissingToolchains::ROUTES[MissingToolchains::CPP_ROUTE];
    let project = ProbeProject::server_only(&[(path, source)])?;
    let (doctor_ready, doctor) = MissingToolchains::doctor_with_an_empty_path(&project.root()?)?;
    assert!(!doctor_ready, "{doctor}");
    assert!(
        doctor.contains(MissingToolchains::CPP_DOCTOR_LINE),
        "{doctor}"
    );
    Ok(())
}

#[test]
fn javascript_handlers_run_with_bun_when_only_bun_is_on_the_path() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(MissingToolchains::NODE, MissingToolchains::VERSION_FLAG) {
        return Ok(());
    }
    let node = MissingToolchains::node_on_the_path().ok_or("node is not in a PATH folder")?;
    let only_bun = MissingToolchains::folder_with_only_bun(&node)?;
    let project = HandlerProject::new()?;
    project.write(MissingToolchains::WORKER_PATH, MissingToolchains::WORKER)?;
    let output = project
        .invoke(MissingToolchains::WORKER_PATH)
        .args(["--route", "/probe", "--method", "GET"])
        .env(MissingToolchains::PATH, only_bun.path())
        .env_remove(MissingToolchains::JAVASCRIPT_RUNTIME)
        .output()?;
    let printed = MissingToolchains::printed(&output);
    assert!(output.status.success(), "{printed}");
    assert!(printed.contains(MissingToolchains::RAN), "{printed}");
    Ok(())
}
