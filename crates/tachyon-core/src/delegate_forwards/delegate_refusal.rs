use crate::Failure;
use crate::KyckrCode;
use std::path::Path;
use yckr_core::failure::{diagnostic, source_span};

pub(super) struct DelegateRefusal<'a> {
    pub(super) path: &'a Path,
    pub(super) source: &'a str,
}

impl DelegateRefusal<'_> {
    pub(super) fn at(
        &self,
        code: u16,
        (start, length): (usize, usize),
        (message, help): (String, String),
    ) -> Failure {
        let portable = self.path.to_string_lossy().replace('\\', "/");
        let end = (start + length).min(self.source.len());
        Failure::one(diagnostic(
            KyckrCode::of(code),
            message,
            Some(help),
            source_span(&portable, start, end),
        ))
    }
}
