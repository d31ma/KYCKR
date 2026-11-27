pub(crate) use dyckr::kotlin_members::KotlinMembers;
use dyckr::kotlin_member::KotlinMember;
use crate::Failure;
use dyckr::event_module::EventModule;
use std::collections::BTreeSet;
use std::path::Path;
use dyckr::declared_service::declared_service;

pub(crate) trait KotlinMembersExt {
    fn read(path: &Path, source: &str) -> Result<Vec<KotlinMember>, Failure> {
        let events = crate::events::extract(path, source, "tac")?;
        let excluded = Self::excluded(path, source, events.as_ref());
        let source = events
            .as_ref()
            .map_or(source, |module| module.source.as_str());
        let masked = dyckr::source_mask::masked_source(path, source)?;
        KotlinMembers::owned(path, &masked, &excluded)
    }

    fn excluded(path: &Path, source: &str, events: Option<&EventModule>) -> BTreeSet<String> {
        let mut names = dyckr::kotlin_member_syntax::event_members(events);
        let class = declared_service(&path.to_string_lossy(), source).unwrap_or_default();
        names.extend(crate::template::RequiredFields::injected_fields(
            path,
            source,
            &class,
            &BTreeSet::new(),
        ));
        names
    }
}

impl KotlinMembersExt for KotlinMembers {}
