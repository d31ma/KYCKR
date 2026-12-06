use super::{DeclaredHandler, HandlerSource};
use crate::project::{DiscoveryChecks, ProjectDiscovery, ScheduledWorker};
use crate::{Failure, Project};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use yckr_diagnostics::Diagnostic;

#[derive(Clone, Debug)]
pub struct PreparedProject {
    project: Project,
    sources: BTreeMap<String, HandlerSource>,
}

impl PreparedProject {
    pub fn discover(root: impl AsRef<Path>, pages: &dyn DiscoveryChecks) -> Result<Self, Failure> {
        let preparer = Preparer::new(pages);
        let project = ProjectDiscovery::discover_checked(root, &preparer)?;
        Ok(Self {
            project,
            sources: preparer.sources.into_inner(),
        })
    }

    pub fn prepare(project: Project) -> Result<Self, Failure> {
        let capability = project.capability();
        let mut sources = BTreeMap::new();
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for declared in project.invocation_sources() {
            Self::prepare_one(declared, &capability, &mut sources, &mut diagnostics);
        }
        if !diagnostics.is_empty() {
            return Err(Failure::new(diagnostics));
        }
        Ok(Self { project, sources })
    }

    fn prepare_one(
        declared: &Arc<DeclaredHandler>,
        capability: &cap_std::fs::Dir,
        sources: &mut BTreeMap<String, HandlerSource>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if sources.contains_key(declared.relative_path()) {
            return;
        }
        match HandlerSource::prepare(declared, capability) {
            Ok(source) => {
                sources.insert(String::from(declared.relative_path()), source);
            }
            Err(failure) => diagnostics.extend_from_slice(failure.diagnostics()),
        }
    }

    #[must_use]
    pub const fn project(&self) -> &Project {
        &self.project
    }

    #[must_use]
    pub fn into_project(self) -> Project {
        self.project
    }

    #[must_use]
    pub fn source(&self, declared: &DeclaredHandler) -> &HandlerSource {
        &self.sources[declared.relative_path()]
    }

    #[must_use]
    pub fn middleware(&self) -> Option<&HandlerSource> {
        self.project
            .middleware()
            .map(|declared| self.source(declared))
    }

    #[must_use]
    pub fn identity_provider(&self) -> Option<&HandlerSource> {
        self.project
            .identity_provider()
            .map(|declared| self.source(declared))
    }

    pub fn invocation_sources(&self) -> impl Iterator<Item = &HandlerSource> + '_ {
        self.project
            .invocation_sources()
            .map(|declared| self.source(declared))
    }

    #[must_use]
    pub fn workers(&self) -> &[ScheduledWorker] {
        self.project.workers()
    }
}

struct Preparer<'a> {
    sources: RefCell<BTreeMap<String, HandlerSource>>,
    pages: &'a dyn DiscoveryChecks,
}

impl<'a> Preparer<'a> {
    fn new(pages: &'a dyn DiscoveryChecks) -> Self {
        Self {
            sources: RefCell::new(BTreeMap::new()),
            pages,
        }
    }
}

impl DiscoveryChecks for Preparer<'_> {
    fn check_handler(
        &self,
        handler: &Arc<DeclaredHandler>,
        project: &cap_std::fs::Dir,
    ) -> Result<(), Failure> {
        let source = HandlerSource::prepare(handler, project)?;
        self.sources
            .borrow_mut()
            .insert(String::from(handler.relative_path()), source);
        Ok(())
    }

    fn check_views<'a>(
        &self,
        project: &cap_std::fs::Dir,
        views: &mut dyn Iterator<Item = (&'a Path, &'a [u8])>,
    ) -> Vec<Diagnostic> {
        self.pages.check_views(project, views)
    }
}
