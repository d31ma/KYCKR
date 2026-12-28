use super::{OwnedSourceRoot, capture_runtime_sources, portable, validated_source_text};
use crate::Failure;
use crate::KyckrCode;
use cap_std::fs::Dir;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use yckr_core::failure::{diagnostic, source_span};

pub(super) struct CapturedSources {
    files: BTreeMap<PathBuf, Vec<u8>>,
}

impl CapturedSources {
    pub(super) fn capture(project: &Dir, relative_source: &Path) -> Result<Self, Failure> {
        let files = capture_runtime_sources(project, relative_source, &portable(relative_source))?;
        Ok(Self { files })
    }

    pub(super) fn text_of(&self, relative_source: &Path) -> Result<Vec<u8>, Failure> {
        let portable = portable(relative_source);
        let bytes = self
            .files
            .get(relative_source)
            .cloned()
            .ok_or_else(|| Self::missing(&portable))?;
        validated_source_text(&bytes, &portable)?;
        Ok(bytes)
    }

    pub(super) fn stage(&self, portable: &str) -> Result<Arc<OwnedSourceRoot>, Failure> {
        let source_root = OwnedSourceRoot::new_project(portable)?;
        let forwards = crate::delegate_forwards::DelegateForwards::new(
            self.files
                .iter()
                .map(|(relative, captured)| (relative.as_path(), captured.as_slice())),
        );
        for (relative, captured) in &self.files {
            Self::check_layout(relative, captured)?;
            let written = forwards.staged(relative, captured)?;
            let staged = written
                .as_deref()
                .map_or(captured.as_slice(), str::as_bytes);
            source_root.stage(relative, staged, portable)?;
        }
        Ok(source_root)
    }

    fn check_layout(relative: &Path, captured: &[u8]) -> Result<(), Failure> {
        crate::annotation_layout::reject_reserved_folder(relative)?;
        let source = std::str::from_utf8(captured)
            .ok()
            .filter(|_| crate::convention::is_yon_language(relative));
        source.map_or(Ok(()), |source| {
            crate::annotation_layout::validate(relative, source)
        })
    }

    fn missing(portable: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(2001),
            format!("Cannot inspect handler source '{portable}': source does not exist"),
            None,
            source_span(portable, 0, portable.len()),
        ))
    }
}
