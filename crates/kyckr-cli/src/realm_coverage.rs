use crate::other_realm::OtherRealm;
use kyckr::Failure;
use std::path::Path;
use yckr_cli::CliFailure;
use yckr_source::method_coverage::{ClassCoverage, CoverageReport, CoverageText, RecordedCalls};

pub struct RealmCoverage;

impl RealmCoverage {
    const UNTESTED: u16 = 2022;
    const UNTESTED_MESSAGE: &'static str =
        "One or more public methods of an annotated class were not called by a test case.";
    const UNTESTED_HINT: &'static str =
        "Call each listed method from a test* case, or drop the class-level annotation.";

    pub fn check(
        project: &Path,
        own_realm: &str,
        own_calls: &RecordedCalls,
        other: &OtherRealm,
        strict: bool,
    ) -> Result<(), Failure> {
        let built = CoverageReport::build(project, own_calls.clone())?;
        let own = OtherRealm::in_realm(built.classes, own_realm);
        let own_untested = Self::has_untested(&own);
        let other_classes = other.classes(project)?;
        let report = CoverageReport {
            classes: [own, other_classes].concat(),
        };
        Self::print(&report, strict);
        Self::verdict([strict, own_untested] == [true, true])
    }

    fn has_untested(classes: &[ClassCoverage]) -> bool {
        classes.iter().any(|class| !class.uncovered().is_empty())
    }

    fn print(report: &CoverageReport, strict: bool) {
        if report.total() == 0 {
            return;
        }
        Self::show(report, strict);
    }

    fn show(report: &CoverageReport, strict: bool) {
        println!("{}", CoverageText::summary(report));
        Self::print_lines(&Self::lines(report, strict));
    }

    fn print_lines(lines: &[String]) {
        for line in lines {
            println!("{line}");
        }
    }

    fn lines(report: &CoverageReport, strict: bool) -> Vec<String> {
        if strict {
            return CoverageText::details(report);
        }
        CoverageText::missing(report)
    }

    fn verdict(refused: bool) -> Result<(), Failure> {
        if !refused {
            return Ok(());
        }
        Err(CliFailure::create(
            Self::UNTESTED,
            Self::UNTESTED_MESSAGE,
            Self::UNTESTED_HINT,
        ))
    }
}
