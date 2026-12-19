use cohesion_scan::{Report, Scan};
use std::error::Error;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn Error>>;

struct Ceilings;

impl Ceilings {
    const TOTAL: &'static str = "BASELINE";
    const DUPLICATION: &'static str = "DUPLICATION_BASELINE";
    const STRUCTURE: &'static str = "STRUCTURE_BASELINE";
    const FILE_NAME: &'static str = "FILE_NAME_BASELINE";

    fn tool_folder() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn report() -> Result<Report, Box<dyn Error>> {
        Ok(Scan::repository(&Self::tool_folder().join("../.."))?)
    }

    fn ceiling(file: &str) -> Result<usize, Box<dyn Error>> {
        let path: &Path = &Self::tool_folder().join(file);
        Ok(std::fs::read_to_string(path)?.trim().parse()?)
    }
}

#[test]
fn cohesion_violations_stay_at_or_below_their_ceiling() -> TestResult {
    let ceiling = Ceilings::ceiling(Ceilings::TOTAL)?;
    let total = Ceilings::report()?.total;
    assert!(
        total <= ceiling,
        "{total} cohesion violations, ceiling {ceiling}"
    );
    Ok(())
}

#[test]
fn duplicated_blocks_stay_at_or_below_their_ceiling() -> TestResult {
    let ceiling = Ceilings::ceiling(Ceilings::DUPLICATION)?;
    let total = Ceilings::report()?.duplication_total;
    assert!(
        total <= ceiling,
        "{total} duplicated blocks, ceiling {ceiling}"
    );
    Ok(())
}

#[test]
fn structure_violations_stay_at_or_below_their_ceiling() -> TestResult {
    let ceiling = Ceilings::ceiling(Ceilings::STRUCTURE)?;
    let total = Ceilings::report()?.structure_total;
    assert!(
        total <= ceiling,
        "{total} structure violations, ceiling {ceiling}"
    );
    Ok(())
}

#[test]
fn file_name_violations_stay_at_or_below_their_ceiling() -> TestResult {
    let ceiling = Ceilings::ceiling(Ceilings::FILE_NAME)?;
    let total = Ceilings::report()?.file_name_total;
    assert!(
        total <= ceiling,
        "{total} file name violations, ceiling {ceiling}"
    );
    Ok(())
}
