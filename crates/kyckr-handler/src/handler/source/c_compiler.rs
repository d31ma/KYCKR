use super::Failure;
use crate::KyckrCode;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use yckr_core::failure::{diagnostic, source_span};

pub(super) struct CCompiler;

impl CCompiler {
    const CODE: u16 = 1379;
    const SYSTEM: [&'static str; 3] = ["/usr/bin/cc", "/usr/bin/clang", "/usr/bin/gcc"];
    const NAMES: [&'static str; 3] = ["cc", "clang", "gcc"];
    const HELP: &'static str = "Install a C compiler: the Xcode Command Line Tools on macOS (xcode-select --install), gcc or clang from the system packages on Linux, or MinGW-w64 gcc on Windows. Or set yon.handlers.go.cgo to false.";

    pub(super) fn find(portable: &str) -> Result<PathBuf, Failure> {
        let system = Self::system_paths();
        let search = std::env::var_os("PATH").unwrap_or_default();
        Self::find_in(&system, &search, portable)
    }

    pub(super) fn find_in(
        system: &[PathBuf],
        search: &OsStr,
        portable: &str,
    ) -> Result<PathBuf, Failure> {
        let mut candidates = system.to_vec();
        candidates.extend(Self::on_search_path(search));
        candidates
            .into_iter()
            .find(|candidate| candidate.is_file())
            .ok_or_else(|| Self::missing(portable))
    }

    fn system_paths() -> Vec<PathBuf> {
        if cfg!(windows) {
            return Vec::new();
        }
        Self::SYSTEM.iter().map(PathBuf::from).collect()
    }

    fn on_search_path(search: &OsStr) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in std::env::split_paths(search) {
            found.extend(Self::in_folder(&folder));
        }
        found
    }

    fn in_folder(folder: &Path) -> Vec<PathBuf> {
        let suffix = if cfg!(windows) { ".exe" } else { "" };
        Self::NAMES
            .iter()
            .map(|name| folder.join(format!("{name}{suffix}")))
            .collect()
    }

    fn missing(portable: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            format!(
                "'{portable}' needs a C compiler because yon.handlers.go.cgo is true, and none was found."
            ),
            Some(String::from(Self::HELP)),
            source_span(portable, 0, portable.len()),
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::CCompiler;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    #[test]
    fn no_c_compiler_on_an_empty_search_path_fails_with_ky1379() {
        let failure = CCompiler::find_in(&[], OsStr::new(""), "server/workers/length.go")
            .expect_err("no compiler");
        let rendered = failure.to_string();
        assert!(rendered.contains("KY1379"), "{rendered}");
        assert!(rendered.contains("Install a C compiler"), "{rendered}");
        assert!(rendered.contains("length.go"), "{rendered}");
    }

    #[test]
    fn a_system_compiler_comes_before_one_on_the_search_path() {
        let folder = tempfile::tempdir().expect("folder");
        let system = folder.path().join("system-cc");
        std::fs::write(&system, b"").expect("system compiler");
        let path_folder = tempfile::tempdir().expect("search folder");
        std::fs::write(path_folder.path().join("clang"), b"").expect("search compiler");
        let found = CCompiler::find_in(
            std::slice::from_ref(&system),
            path_folder.path().as_os_str(),
            "server/workers/length.go",
        )
        .expect("compiler");
        assert_eq!(found, system);
    }

    #[test]
    fn a_compiler_on_the_search_path_is_found_when_no_system_one_exists() {
        let path_folder = tempfile::tempdir().expect("search folder");
        let expected = path_folder.path().join("gcc");
        std::fs::write(&expected, b"").expect("search compiler");
        let missing = vec![PathBuf::from("/no/such/cc")];
        let found = CCompiler::find_in(
            &missing,
            path_folder.path().as_os_str(),
            "server/workers/length.go",
        )
        .expect("compiler");
        assert_eq!(found, expected);
    }
}
