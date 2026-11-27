use std::path::PathBuf;
use yckr_core::cpp_file::CppFile;

pub(crate) struct CppYonHandler {
    pub(crate) path: PathBuf,
    pub(crate) file: CppFile,
    pub(crate) source: String,
}
