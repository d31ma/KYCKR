use super::{
    FsharpAnswer, FsharpBehaviors, FsharpMarkers, FsharpSource, FsharpTestConstruction, FsharpView,
    FsharpYon,
};
use crate::Failure;
use crate::behavior::HttpClientSourceExt;
use crate::behavior::ServiceRolesExt;
use crate::behavior::{DetachedCsharp, ServiceRoles, TestAssert};
use crate::yon::Lowered;
use std::fmt::Write as _;
use std::path::Path;
use yckr_core::http_client_source::HttpClientSource;

pub(crate) struct FsharpTestUnit;

impl FsharpTestUnit {
    const DRIVER_START: &'static str = "\nsealed class Handler\n{\n    public static object POST()\n    {\n        var cases = new List<object>();\n";
    const DRIVER_END: &'static str = "        return new Dictionary<string, object> { [\"unit\"] = __UNIT__, [\"cases\"] = cases };\n    }\n\n    static void Run(List<object> cases, string name, Action test)\n    {\n        TestBehaviors.Current = __CONTEXT__;\n        BehaviorCalls.TakeJson();\n        try\n        {\n            test();\n            cases.Add(new Dictionary<string, object> { [\"name\"] = name, [\"passed\"] = true, [\"called\"] = Called() });\n        }\n        catch (Exception error)\n        {\n            cases.Add(new Dictionary<string, object> { [\"name\"] = name, [\"passed\"] = false, [\"error\"] = error.Message, [\"called\"] = Called() });\n        }\n        finally\n        {\n            TestBehaviors.Current.Dispose();\n            TestBehaviors.Current = null;\n        }\n    }\n\n    static string[] Called() => System.Text.Json.JsonSerializer.Deserialize<string[]>(BehaviorCalls.TakeJson());\n}\n";
    const CURRENT_CONTEXT: &'static str =
        "\npublic static class TestBehaviors\n{\n    public static BehaviorContext Current;\n}\n";
    const CONTEXT_MEMBER: &'static str = "\ntype __UNIT__ with\n    member this.behaviors : BehaviorContext = TestBehaviors.Current\n";
    const UNIT: &'static str = "__UNIT__";
    const TAC: &'static str = "tac";
    const CONTEXT: &'static str = "__CONTEXT__";
    const NO_UNIT: &'static str =
        "A test unit declares Test on one class; this source declares none.";

    pub(crate) fn lower(
        source: &Path,
        contents: &str,
        view: &FsharpView,
        environment: &str,
    ) -> Result<Option<Lowered>, Failure> {
        let unit = crate::behavior::test_configuration_name(view.path(), view.text(), environment)
            .map_err(|failure| view.failure(&failure))?;
        unit.map(|_| Self::program(source, contents, view, environment))
            .transpose()
    }

    fn program(
        source: &Path,
        contents: &str,
        view: &FsharpView,
        environment: &str,
    ) -> Result<Lowered, Failure> {
        let name = source
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let calls = Self::case_calls(view, environment)?;
        let detached = Self::detached(source, view, environment)?;
        let roles = FsharpBehaviors::program(view, &FsharpMarkers::strip(contents), &detached)
            .map_err(|message| FsharpYon::failure(source, &message))?;
        let construction = FsharpTestConstruction::members(name, contents, view)?;
        let fsharp = format!(
            "{roles}{}{}{construction}",
            TestAssert::FSHARP,
            Self::CONTEXT_MEMBER.replace(Self::UNIT, name)
        );
        let driver = format!(
            "{}{}{}",
            view.usings(),
            detached.setups,
            Self::driver(name, &calls, &detached.test_context)
        );
        let runtime = format!("{}{}", detached.runtime, Self::CURRENT_CONTEXT);
        Ok(Lowered {
            source: FsharpSource::with_generated(
                &fsharp,
                &FsharpSource::with_runtime(&driver, &runtime),
            ),
            routes: Vec::new(),
            topics: crate::events::TopicUse::default(),
        })
    }

    fn detached(
        source: &Path,
        view: &FsharpView,
        environment: &str,
    ) -> Result<DetachedCsharp, Failure> {
        let text = FsharpAnswer::exchange_text(&Self::behavior_text(view, environment)?);
        let detached = crate::behavior::detached_csharp(view.path(), &text, environment)
            .map_err(|failure| view.failure(&failure))?;
        detached
            .map(DetachedCsharp::without_page_storage)
            .ok_or_else(|| FsharpYon::failure(source, Self::NO_UNIT))
    }

    fn case_calls(view: &FsharpView, environment: &str) -> Result<Vec<(String, String)>, Failure> {
        let rewritten = HttpClientSource::rewrite(view.path(), view.text())
            .map_err(|failure| view.failure(&failure))?;
        let Some(rewritten) = rewritten else {
            return crate::behavior::csharp_case_calls(view.path(), view.text(), environment)
                .map_err(|failure| view.failure(&failure));
        };
        let text = Self::without_roles(view, &rewritten, environment)?;
        crate::behavior::csharp_case_calls(view.path(), &text, environment)
            .map_err(|failure| view.failure(&failure))
    }

    fn without_roles(view: &FsharpView, text: &str, environment: &str) -> Result<String, Failure> {
        let tac = environment == Self::TAC;
        let read = tac.then(|| {
            ServiceRoles::read(view.path(), text)
                .map(|roles| roles.source)
                .map_err(|failure| view.failure(&failure))
        });
        read.unwrap_or_else(|| Ok(text.to_owned()))
    }

    fn behavior_text(view: &FsharpView, environment: &str) -> Result<String, Failure> {
        if environment != Self::TAC {
            return Ok(view.text().to_owned());
        }
        ServiceRoles::read(view.path(), view.text())
            .map(|roles| roles.source)
            .map_err(|failure| view.failure(&failure))
    }

    fn driver(name: &str, calls: &[(String, String)], context: &str) -> String {
        let mut driver = String::from(Self::DRIVER_START);
        for (case, call) in calls {
            let _ = writeln!(
                driver,
                "        Run(cases, {}, () => new {name}().{call});",
                Self::quoted(case)
            );
        }
        driver.push_str(
            &Self::DRIVER_END
                .replace(Self::UNIT, &Self::quoted(name))
                .replace(Self::CONTEXT, context),
        );
        driver
    }

    fn quoted(text: &str) -> String {
        serde_json::Value::String(text.to_owned()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{FsharpTestUnit, FsharpView};
    use std::path::Path;

    #[test]
    fn every_case_and_input_becomes_one_run_of_the_driver() {
        let calls = [
            (String::from("testDoubles"), String::from("testDoubles()")),
            (String::from("testKeeps[1]"), String::from("testKeeps(5)")),
        ];
        let driver = FsharpTestUnit::driver("CatalogServiceTest", &calls, "Behaviors.create()");
        assert!(driver.contains(
            "Run(cases, \"testDoubles\", () => new CatalogServiceTest().testDoubles());"
        ));
        assert!(driver.contains(
            "Run(cases, \"testKeeps[1]\", () => new CatalogServiceTest().testKeeps(5));"
        ));
        assert!(driver.contains("[\"unit\"] = \"CatalogServiceTest\""));
    }

    #[test]
    fn a_unit_lists_its_value_source_inputs_and_gets_assert() {
        let source = "[<Test(typeof<CatalogTestSetup>)>]\ntype CatalogServiceTest() =\n    member this.Twice(value: int) : int =\n        value * 2\n\n    member this.testDoublesAValue() : unit =\n        Assert.equals(8, this.Twice(4))\n\n    [<ValueSource([1, \"two\"])>]\n    member this.testKeepsAnInput(value: obj) : unit =\n        Assert.isTrue(not (isNull value))\n";
        let path = Path::new("server/tests/CatalogServiceTest.fs");
        let view = FsharpView::new(path, source);
        let lowered = FsharpTestUnit::lower(path, source, &view, "yon")
            .unwrap_or_else(|failure| panic!("{failure:?}"))
            .unwrap_or_else(|| panic!("a test unit"));
        let (fsharp, csharp) = crate::fsharp_source::FsharpSource::split(&lowered.source);
        assert!(fsharp.contains("\ntype Assert =\n"), "{fsharp}");
        for run in [
            "Run(cases, \"testDoublesAValue\", () => new CatalogServiceTest().testDoublesAValue());",
            "Run(cases, \"testKeepsAnInput[1]\", () => new CatalogServiceTest().testKeepsAnInput(1));",
            "Run(cases, \"testKeepsAnInput[2]\", () => new CatalogServiceTest().testKeepsAnInput(\"two\"));",
        ] {
            assert!(csharp.contains(run), "{run} missing from {csharp}");
        }
        assert!(!csharp.contains("Twice"), "{csharp}");
    }
}
