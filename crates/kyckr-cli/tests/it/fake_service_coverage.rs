use crate::coverage_project::CoverageProject;
use crate::one_test_per_case::one_test_per_case;
use std::error::Error;

struct FakedService {
    extension: &'static str,
    program: &'static str,
}

impl FakedService {
    const CASES: [Self; 3] = [
        Self {
            extension: "js",
            program: "bun",
        },
        Self {
            extension: "ts",
            program: "bun",
        },
        Self {
            extension: "rb",
            program: "ruby",
        },
    ];
    const SERVICE_UNIT: &'static str = "server/tests/GreetingServiceTest";
    const MISSING: &'static str = "missing  message";
    const CALLED: &'static str = "called   message (first by GreetingServiceTest.";

    fn for_extension(extension: &str) -> &'static Self {
        Self::CASES
            .iter()
            .find(|case| case.extension == extension)
            .unwrap_or_else(|| panic!("no faked-service case for {extension}"))
    }

    fn check(&self) -> Result<(), Box<dyn Error>> {
        if !CoverageProject::available(self.program) {
            eprintln!(
                "skipping {}: {} is unavailable",
                self.extension, self.program
            );
            return Ok(());
        }
        let project = CoverageProject::with_controller_units(self.extension)?;
        let unit = format!("{}.{}", Self::SERVICE_UNIT, self.extension);
        let service_test = project.take(&unit)?;
        project.fails_with(self.extension, &[Self::MISSING])?;
        project.write(&unit, &service_test)?;
        project.passes_with(self.extension, &[Self::CALLED])
    }
}

fn a_fake_call_leaves_the_service_uncovered(extension: &str) {
    FakedService::for_extension(extension)
        .check()
        .unwrap_or_else(|error| panic!("{error}"));
}

one_test_per_case!(
    a_call_on_a_fake_does_not_cover_the_real_service,
    a_fake_call_leaves_the_service_uncovered,
    all FakedService::CASES.map(|case| case.extension),
    [
        javascript => "js",
        typescript => "ts",
        ruby => "rb",
    ]
);
