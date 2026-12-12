use crate::backend_support::RunningBackend;
use crate::handler_toolchain::HandlerToolchain;
use crate::served_project::ProbeProject;
use std::error::Error;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};

struct CompiledHandlers;

impl CompiledHandlers {
    const ORDER_PATH: &'static str = "server/models/Order.groovy";
    const ORDER: &'static str = "record Order(String name, long count) {}\n";
    const ORDERS_PATH: &'static str = "server/controllers/OrdersController.groovy";
    const ORDERS: &'static str = "import models.Order\n\n@RequestRoute('/orders')\n@Public\nclass OrdersController {\n    @GetRoute\n    List<Order> getOrders() {\n        return [new Order('a', 1)]\n    }\n}\n";
    const ORDERS_ROUTE: &'static str = "/orders";
    const GROOVY: &'static str = "groovyc";
    const VERSION_FLAG: &'static str = "--version";
    const PRODUCTION: &'static str = "--production";
    const PORT: &'static str = "--port";
    const PATH: &'static str = "PATH";
    const HOME_PATH: &'static str = "server/controllers/HomeController.cs";
    const HOME: &'static str = "[RequestRoute(\"/\")]\n[Public]\nsealed class HomeController {\n  [GetRoute]\n  public object Get() => new { };\n}\n";
    const DOTNET: &'static str = "dotnet";
    const PROGRAM_MODE: u32 = 0o700;
    const OWNED: &'static str = "owned\n";
    const RUNTIME_NOT_USABLE: &'static str = "KY2101";
    const PORT_IN_USE: &'static str = "YC1302";
    const OWNED_BUILD: &'static str = r#"#!/bin/sh
case "$1" in
  --version) echo 10.0.302; exit 0 ;;
  --list-runtimes) echo 'Microsoft.NETCore.App 10.0.0 [/fake]'; exit 0 ;;
  build)
    for argument do
      if [ "$argument" = '--disable-build-servers' ]; then
        /bin/mkdir -p out
        echo x > out/handler.dll
        echo x > out/handler.deps.json
        echo x > out/handler.runtimeconfig.json
        echo owned > 'MARKER'
        exit 0
      fi
    done
    echo 'error: ambient compiler server is unavailable'
    exit 9 ;;
esac
exit 9
"#;
    const RUNTIME_ONLY: &'static str = "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 10.0.302; exit 0; fi\nif [ \"$1\" = \"--list-runtimes\" ]; then echo 'Microsoft.NETCore.App 10.0.0 [/fake]'; exit 0; fi\nif [ \"$1\" = \"build\" ] && [ \"$2\" = \"Readiness.csproj\" ]; then exit 9; fi\nif [ \"$1\" = \"build\" ]; then /bin/mkdir -p out; echo x > out/handler.dll; echo x > out/handler.deps.json; echo x > out/handler.runtimeconfig.json; exit 0; fi\nexit 9\n";
    const MARKER: &'static str = "MARKER";
    const MARKER_FILE: &'static str = "compiled";

    fn fake_dotnet(folder: &Path, script: &str) -> Result<PathBuf, Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt as _;
        let program = folder.join(Self::DOTNET);
        std::fs::write(&program, script)?;
        std::fs::set_permissions(
            &program,
            std::fs::Permissions::from_mode(Self::PROGRAM_MODE),
        )?;
        Ok(program)
    }

    fn csharp_project() -> Result<ProbeProject, Box<dyn Error>> {
        ProbeProject::server_only(&[(Self::HOME_PATH, Self::HOME)])
    }
}

#[test]
fn a_production_kyckr_serve_answers_a_groovy_controller() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(CompiledHandlers::GROOVY, CompiledHandlers::VERSION_FLAG) {
        return Ok(());
    }
    let project = ProbeProject::server_only(&[
        (CompiledHandlers::ORDER_PATH, CompiledHandlers::ORDER),
        (CompiledHandlers::ORDERS_PATH, CompiledHandlers::ORDERS),
    ])?;
    let (_backend, port) = project.ready(&[CompiledHandlers::PRODUCTION])?;
    let answer = project.get(port, CompiledHandlers::ORDERS_ROUTE, &[])?;
    let (status, body) = ProbeProject::status_and_body(&answer)?;
    assert_eq!(status, ProbeProject::OK, "{answer}");
    let orders: serde_json::Value = serde_json::from_str(&body)?;
    assert_eq!(orders, serde_json::json!([{"name": "a", "count": 1}]));
    Ok(())
}

#[test]
fn csharp_compilation_does_not_reuse_an_ambient_build_server() -> Result<(), Box<dyn Error>> {
    let project = CompiledHandlers::csharp_project()?;
    let tools = tempfile::tempdir()?;
    let marker = tools.path().join(CompiledHandlers::MARKER_FILE);
    let script =
        CompiledHandlers::OWNED_BUILD.replace(CompiledHandlers::MARKER, &marker.to_string_lossy());
    CompiledHandlers::fake_dotnet(tools.path(), &script)?;
    let mut command = project.command(&[]);
    command.env(CompiledHandlers::PATH, tools.path());
    let (_backend, _port) = ProbeProject::port_or_refusal(command)??;
    assert_eq!(std::fs::read_to_string(marker)?, CompiledHandlers::OWNED);
    Ok(())
}

#[test]
fn csharp_runtime_without_sdk_build_capability_fails_before_serve_readiness()
-> Result<(), Box<dyn Error>> {
    let project = CompiledHandlers::csharp_project()?;
    let tools = tempfile::tempdir()?;
    let canary = CompiledHandlers::fake_dotnet(tools.path(), CompiledHandlers::RUNTIME_ONLY)?;
    let occupied = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = occupied.local_addr()?.port().to_string();
    let mut command = project.command(&[CompiledHandlers::PORT, port.as_str()]);
    command.env(CompiledHandlers::PATH, tools.path());
    let refusal = ProbeProject::refusal(command)?;
    assert!(!refusal.contains(RunningBackend::READY), "{refusal}");
    assert!(
        refusal.contains(CompiledHandlers::RUNTIME_NOT_USABLE),
        "{refusal}"
    );
    assert!(
        !refusal.contains(CompiledHandlers::PORT_IN_USE),
        "{refusal}"
    );
    assert!(
        !refusal.contains(canary.to_string_lossy().as_ref()),
        "{refusal}"
    );
    Ok(())
}
