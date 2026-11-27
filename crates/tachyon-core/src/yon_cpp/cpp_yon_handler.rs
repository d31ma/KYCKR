use dyckr::cpp_file::CppFile;
use std::path::PathBuf;

pub(crate) struct CppYonHandler {
    pub(crate) path: PathBuf,
    pub(crate) file: CppFile,
    pub(crate) source: String,
}
