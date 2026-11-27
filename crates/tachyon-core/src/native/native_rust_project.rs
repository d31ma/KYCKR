use super::rust_crate_build::RustCrateBuild;
use std::path::Path;
use yckr_core::native_rust_project::NativeRustProject;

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
        target: yckr_core::cache::root()
            .join(NativeRustProject::CACHE_FOLDER)
            .join(cache_key),
        linker: None,
    }
}
