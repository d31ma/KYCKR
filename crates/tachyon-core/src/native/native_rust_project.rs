use dyckr::native_rust_project::NativeRustProject;
use super::rust_crate_build::RustCrateBuild;
use std::path::Path;

pub(super) fn crate_build<'build>(
    project: &'build NativeRustProject,
    source: &'build Path,
    cache_key: &'build str,
) -> RustCrateBuild<'build> {
    RustCrateBuild {
        declaration: &project.declaration,
        source,
        client_root: &project.client_root,
        vendor: &project.vendor,
        target: dyckr::cache::root()
            .join(NativeRustProject::CACHE_FOLDER)
            .join(cache_key),
        linker: None,
    }
}
