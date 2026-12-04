use std::path::PathBuf;
use yckr_core::rust_native_libraries::RustNativeLibraries;

pub struct RustCompanionOutput {
    pub library: PathBuf,
    pub executables: Vec<PathBuf>,
    pub native_libraries: RustNativeLibraries,
}
