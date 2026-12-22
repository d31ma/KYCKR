use kyckr::Failure;
use std::ffi::OsStr;
use std::path::Path;
use std::time::SystemTime;
use yckr_source::method_coverage::{ClassCoverage, CoverageReport, RecordedCalls};

pub struct OtherRealm {
    name: &'static str,
    command: &'static str,
    record: Option<RecordedCalls>,
}

impl OtherRealm {
    #[must_use]
    pub fn capture(project: &Path, name: &'static str, command: &'static str) -> Self {
        let record = RecordedCalls::read(project);
        let changed = Self::newest_in(&project.join(name));
        let recorded = Self::modified(&RecordedCalls::path(project));
        let current = Self::is_current(record.as_ref(), name, recorded, changed);
        Self {
            name,
            command,
            record: record.filter(|_| current),
        }
    }

    pub fn classes(&self, project: &Path) -> Result<Vec<ClassCoverage>, Failure> {
        let calls = self.record.clone().unwrap_or_default();
        let report = CoverageReport::build(project, calls)?;
        let classes = Self::in_realm(report.classes, self.name);
        Self::print_note(self.note(classes.is_empty()));
        Ok(self.shown(classes))
    }

    #[must_use]
    pub fn in_realm(classes: Vec<ClassCoverage>, realm: &str) -> Vec<ClassCoverage> {
        classes
            .into_iter()
            .filter(|class| Self::belongs(class, realm))
            .collect()
    }

    fn belongs(class: &ClassCoverage, realm: &str) -> bool {
        Path::new(&class.file).iter().next() == Some(OsStr::new(realm))
    }

    fn shown(&self, classes: Vec<ClassCoverage>) -> Vec<ClassCoverage> {
        if self.record.is_some() {
            return classes;
        }
        Vec::new()
    }

    fn note(&self, nothing_to_cover: bool) -> Option<String> {
        if [self.record.is_none(), nothing_to_cover] != [true, false] {
            return None;
        }
        Some(format!(
            "{} coverage: not recorded or out of date. Run {} test to record it.",
            self.name, self.command
        ))
    }

    fn print_note(note: Option<String>) {
        if let Some(line) = note {
            println!("{line}");
        }
    }

    fn is_current(
        record: Option<&RecordedCalls>,
        name: &str,
        recorded: Option<SystemTime>,
        changed: Option<SystemTime>,
    ) -> bool {
        let passed = Self::passed(record, name);
        let fresh = Self::fresh(recorded, changed.unwrap_or(SystemTime::UNIX_EPOCH));
        [passed, fresh] == [true, true]
    }

    fn passed(record: Option<&RecordedCalls>, name: &str) -> bool {
        record.is_some_and(|calls| calls.realm_successful(name))
    }

    fn fresh(recorded: Option<SystemTime>, changed: SystemTime) -> bool {
        recorded.is_some_and(|recorded| changed <= recorded)
    }

    fn newest_in(folder: &Path) -> Option<SystemTime> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Self::newest_of(&entry.path()))
            .max()
    }

    fn newest_of(path: &Path) -> Option<SystemTime> {
        if path.is_dir() {
            return Self::newest_in(path);
        }
        Self::modified(path)
    }

    fn modified(path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    }
}
