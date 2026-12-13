use super::HandlerRuntimePrograms;
use crate::Failure;
use crate::KyckrCode;
use crate::handler::HandlerSource;
use crate::handler::readiness::{BackendLanguage, RuntimeRequirement};
use command_group::{AsyncCommandGroup, AsyncGroupChild};
use std::path::Path;
use tokio::process::Command;
use yckr_core::failure::diagnostic;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum RuntimeIdentity {
    JavaScript { configured: bool },
    Python { configured: bool },
    Ruby { configured: bool },
    Java,
    Php,
    Lua,
    Dotnet,
    Firecracker,
    PreparedArtifact,
}

impl RuntimeIdentity {
    const JAVASCRIPT: [Self; 2] = [
        Self::JavaScript { configured: false },
        Self::JavaScript { configured: true },
    ];
    #[cfg(windows)]
    const DEFAULT_PYTHON_LABEL: &str = "Yon Python runtime 'python'";
    #[cfg(not(windows))]
    const DEFAULT_PYTHON_LABEL: &str = "Yon Python runtime 'python3'";

    pub(super) fn from_source(source: &HandlerSource, runtimes: &HandlerRuntimePrograms) -> Self {
        Self::for_language(
            BackendLanguage::from_path(Path::new(source.relative_path())),
            runtimes,
        )
    }

    pub(super) fn runs_javascript(self) -> bool {
        Self::JAVASCRIPT.contains(&self)
    }

    pub(super) fn spawn(self, command: &mut Command) -> Result<AsyncGroupChild, Failure> {
        command
            .group()
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| self.spawn_failure(&error))
    }

    fn for_language(language: Option<BackendLanguage>, runtimes: &HandlerRuntimePrograms) -> Self {
        match language {
            Some(BackendLanguage::JavaScript | BackendLanguage::TypeScript) => Self::JavaScript {
                configured: !HandlerRuntimePrograms::is_default_javascript(&runtimes.javascript),
            },
            Some(BackendLanguage::Python) => Self::Python {
                configured: runtimes.python != Path::new(HandlerRuntimePrograms::DEFAULT_PYTHON),
            },
            Some(BackendLanguage::Ruby) => Self::Ruby {
                configured: runtimes.ruby != Path::new(HandlerRuntimePrograms::DEFAULT_RUBY),
            },
            Some(BackendLanguage::Java | BackendLanguage::Groovy | BackendLanguage::Kotlin) => {
                Self::Java
            }
            Some(BackendLanguage::Php) => Self::Php,
            Some(BackendLanguage::Lua) => Self::Lua,
            Some(BackendLanguage::CSharp | BackendLanguage::FSharp) => Self::Dotnet,
            Some(
                BackendLanguage::Rust
                | BackendLanguage::Dart
                | BackendLanguage::Go
                | BackendLanguage::Cpp,
            )
            | None => Self::PreparedArtifact,
        }
    }

    fn spawn_failure(self, error: &std::io::Error) -> Failure {
        if error.kind() == std::io::ErrorKind::NotFound && self != Self::PreparedArtifact {
            return self.missing();
        }
        Failure::one(diagnostic(
            KyckrCode::from_number(2101),
            "Cannot start the selected handler runtime.",
            Some(String::from(
                "Check the runtime installation, permissions, and deployment policy.",
            )),
            None,
        ))
    }

    fn missing(self) -> Failure {
        let (name, help) = self.name_and_help();
        Failure::one(diagnostic(
            KyckrCode::from_number(2112),
            format!("Required {name} was not found."),
            Some(String::from(help)),
            None,
        ))
    }

    fn name_and_help(self) -> (&'static str, &'static str) {
        match self {
            Self::JavaScript { configured: false } => (
                "Yon JavaScript runtime 'node'",
                "Install Node.js or Bun, or configure runtimes.javascript.",
            ),
            Self::JavaScript { configured: true } => (
                "configured Yon JavaScript runtime",
                "Correct runtimes.javascript or --javascript-runtime.",
            ),
            Self::Python { configured: false } => (
                Self::DEFAULT_PYTHON_LABEL,
                "Install Python or configure runtimes.python.",
            ),
            Self::Python { configured: true } => (
                "configured Yon Python runtime",
                "Correct runtimes.python or --python-runtime.",
            ),
            Self::Ruby { configured: false } => (
                "Yon Ruby runtime 'ruby'",
                "Install Ruby 3.3 or newer, or configure runtimes.ruby.",
            ),
            Self::Ruby { configured: true } => (
                "configured Yon Ruby runtime",
                "Correct runtimes.ruby or --ruby-runtime.",
            ),
            Self::Java => ("Yon Java runtime 'java'", "Install a supported JDK."),
            Self::Php => (RuntimeRequirement::PHP_LABEL, RuntimeRequirement::PHP_HELP),
            Self::Lua => (RuntimeRequirement::LUA_LABEL, RuntimeRequirement::LUA_HELP),
            Self::Dotnet => (
                "Yon C# runtime 'dotnet'",
                "Install the .NET SDK and Microsoft.NETCore.App runtime.",
            ),
            Self::Firecracker => (
                "configured Firecracker driver",
                "Correct handlers.isolation.firecracker.driver in server/application.json.",
            ),
            Self::PreparedArtifact => (
                "prepared Yon handler artifact",
                "Restart Tachyon so the handler artifact can be prepared again.",
            ),
        }
    }
}
