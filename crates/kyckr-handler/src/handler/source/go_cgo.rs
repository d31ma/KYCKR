use super::{CCompiler, Failure, invalid_source};
use crate::KyckrCode;
use cap_std::fs::Dir;
use serde_json::Value;
use std::path::PathBuf;
use yckr_core::failure::{diagnostic, source_span};
use yckr_source::application::ServerOverrides;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct GoCgo {
    enabled: bool,
}

impl GoCgo {
    const CODE: u16 = 1378;
    const POINTER: &'static str = "/yon/handlers/go/cgo";
    const IMPORT_LINE: &'static str = "import \"C\"";
    const SWITCH: &'static str = "CGO_ENABLED";
    const C_VARIABLES: [&'static str; 8] = [
        "CC",
        "CXX",
        "CGO_CFLAGS",
        "CGO_CPPFLAGS",
        "CGO_CXXFLAGS",
        "CGO_FFLAGS",
        "CGO_LDFLAGS",
        "PKG_CONFIG",
    ];

    pub(super) fn read(project: &Dir, portable: &str) -> Result<Self, Failure> {
        let application = crate::ApplicationConfig::load_directory_for_server(
            project,
            &ServerOverrides::default(),
        )?;
        let document = Self::document(application.handler_json(), portable)?;
        Self::from_document(&document, portable)
    }

    pub(super) fn from_document(document: &Value, portable: &str) -> Result<Self, Failure> {
        let enabled = Self::switch(document.pointer(Self::POINTER), portable)?;
        Ok(Self { enabled })
    }

    pub(super) fn identity(self) -> &'static str {
        Self::identity_of(self.enabled)
    }

    pub(super) fn check_sources(
        self,
        sources: &[(PathBuf, String)],
        portable: &str,
    ) -> Result<(), Failure> {
        let importer = Self::first_importer(self.enabled, sources);
        importer.map_or(Ok(()), |file| Err(Self::not_enabled(portable, &file)))
    }

    pub(super) fn apply(
        self,
        command: &mut std::process::Command,
        portable: &str,
    ) -> Result<(), Failure> {
        Self::clear_c_variables(command);
        command.env(Self::SWITCH, Self::switch_value(self.enabled));
        Self::set_compiler(self.enabled, command, portable)
    }

    fn document(json: Option<&str>, portable: &str) -> Result<Value, Failure> {
        json.map_or(Ok(Value::Null), |text| {
            serde_json::from_str(text).map_err(|_| {
                invalid_source(
                    portable,
                    "The handler settings in server/application.json cannot be read.",
                )
            })
        })
    }

    fn switch(value: Option<&Value>, portable: &str) -> Result<bool, Failure> {
        match value {
            None => Ok(false),
            Some(Value::Bool(enabled)) => Ok(*enabled),
            Some(_) => Err(Self::failure(
                portable,
                String::from(
                    "yon.handlers.go.cgo in server/application.json must be true or false.",
                ),
            )),
        }
    }

    fn identity_of(enabled: bool) -> &'static str {
        if enabled { "cgo:on" } else { "cgo:off" }
    }

    fn switch_value(enabled: bool) -> &'static str {
        if enabled { "1" } else { "0" }
    }

    fn first_importer(enabled: bool, sources: &[(PathBuf, String)]) -> Option<String> {
        if enabled {
            return None;
        }
        sources
            .iter()
            .find(|(_, text)| Self::imports_c(text))
            .map(|(name, _)| name.to_string_lossy().replace('\\', "/"))
    }

    fn imports_c(text: &str) -> bool {
        text.lines()
            .any(|line| line.trim_start().starts_with(Self::IMPORT_LINE))
    }

    fn clear_c_variables(command: &mut std::process::Command) {
        for name in Self::C_VARIABLES {
            command.env_remove(name);
        }
    }

    fn set_compiler(
        enabled: bool,
        command: &mut std::process::Command,
        portable: &str,
    ) -> Result<(), Failure> {
        if !enabled {
            return Ok(());
        }
        command.env("CC", CCompiler::find(portable)?);
        Ok(())
    }

    fn not_enabled(portable: &str, file: &str) -> Failure {
        Self::failure(
            portable,
            format!(
                "'{file}' imports \"C\", but cgo is off for Go handlers. Set yon.handlers.go.cgo to true in server/application.json to build it with the system C compiler."
            ),
        )
    }

    fn failure(portable: &str, message: String) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            message,
            Some(String::from(
                "C code in a Go handler runs with the handler's rights, and KYCKR's in-language checks do not see inside it (see the cgo section of the Go handler documentation).",
            )),
            source_span(portable, 0, portable.len()),
        ))
    }
}
