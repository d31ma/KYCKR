#![allow(clippy::expect_used)]

use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use yckr_contracts::{HandlerRequest, HttpMethod};

struct FsharpCoverage;

impl FsharpCoverage {
    const SERVICE: &str = "[<Service>]\ntype CatalogService() =\n    member this.Total() : int = 2\n\n    member this.Load(name: string) : string =\n        let trimmed = name.Trim()\n        trimmed\n\n    member this.Untested() : int = 3\n";
    const SETUP: &str = "[<TestSetup>]\ntype CatalogTestSetup() =\n    static member configure(execution: BehaviorExecution) : BehaviorAdapters =\n        BehaviorAdapters()\n";
    const UNIT: &str = "[<Test(typeof<CatalogTestSetup>)>]\ntype CatalogServiceTest() =\n    member this.testTotals() : unit =\n        Assert.equals(2, CatalogService().Total())\n\n    member this.testLoads() : unit =\n        Assert.equals(\"x\", CatalogService().Load(\" x \"))\n";
    const EXPECTED: [(&str, &str); 2] = [
        ("testTotals", "CatalogService.Total"),
        ("testLoads", "CatalogService.Load"),
    ];

    fn dotnet_available() -> bool {
        let found = crate::support::program_probe::ProgramProbe::answers("dotnet", "--version");
        crate::support::toolchain::Toolchain::checked("dotnet", found)
    }

    fn project() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (folder, name, source) in [
            ("services", "CatalogService", Self::SERVICE),
            ("tests", "CatalogTestSetup", Self::SETUP),
            ("tests", "CatalogServiceTest", Self::UNIT),
        ] {
            let path = root.path().join(format!("server/{folder}/{name}.fs"));
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
            std::fs::write(path, source).expect("source");
        }
        root
    }

    fn called(case: &serde_json::Value) -> (String, Vec<String>) {
        let name = case["name"].as_str().expect("case name").to_owned();
        let called: Vec<String> =
            serde_json::from_value(case["called"].clone()).expect("called members");
        (name, called)
    }

    fn assert_called(cases: &[(String, Vec<String>)]) {
        let expected: Vec<(String, Vec<String>)> = Self::EXPECTED
            .iter()
            .map(|(case, key)| ((*case).to_owned(), vec![(*key).to_owned()]))
            .collect();
        assert_eq!(cases, expected);
    }
}

#[tokio::test]
async fn an_fsharp_yon_case_reports_the_members_it_called() {
    if !FsharpCoverage::dotnet_available() {
        return;
    }
    let root = FsharpCoverage::project();
    let relative = "server/tests/CatalogServiceTest.fs";
    let source = HandlerSource::discover(root.path(), relative)
        .unwrap_or_else(|failure| panic!("F# discovery: {failure}"));
    let supervisor =
        HandlerSupervisor::new(HandlerSupervisorOptions::default()).expect("supervisor");
    let response = supervisor
        .invoke(
            &source,
            &HandlerRequest::route("test_unit", "/", HttpMethod::Post),
            &HandlerCancellation::default(),
        )
        .await
        .unwrap_or_else(|error| panic!("F# invocation: {error:?}"));
    assert!(response.error.is_none(), "{:?}", response.error);
    let body = response.body.expect("body").data;
    let report: serde_json::Value = serde_json::from_str(&body).expect("JSON report");
    let cases: Vec<(String, Vec<String>)> = report["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(FsharpCoverage::called)
        .collect();
    FsharpCoverage::assert_called(&cases);
}
