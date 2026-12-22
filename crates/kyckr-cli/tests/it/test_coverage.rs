use crate::coverage_project::CoverageProject;
use crate::one_test_per_case::one_test_per_case;
use std::error::Error;

struct NamedMethod {
    extension: &'static str,
    program: &'static str,
    method: &'static str,
    case: &'static str,
    service: &'static str,
    setup: &'static str,
    unit: &'static str,
    named: &'static str,
    called: &'static str,
}

impl NamedMethod {
    const CHECK: &'static str = "CHECK";
    const MISSING_CODE: &'static str = "YC2022";
    const SETTINGS_PATH: &'static str = "server/application.json";
    const SETTINGS: &'static str = r#"{"visibility":{"check":false}}"#;
    const CASES: [Self; 13] = [
        Self {
            extension: "js",
            program: "bun",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n  total() { return 2; }\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n  static configure() { return {}; }\n}\n",
            unit: "@Test(CounterTestSetup, {\"partition\":\"tests\"})\nexport default class CounterServiceTest {\n  async testCounts() {\n    Assert.isTrue(CHECK, 'counted');\n  }\n}\n",
            named: "'CounterService.total' !== ''",
            called: "this.construct(CounterService).total() === 2",
        },
        Self {
            extension: "ts",
            program: "bun",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n  total(): number { return 2; }\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n  static configure() { return {}; }\n}\n",
            unit: "@Test(CounterTestSetup, {\"partition\":\"tests\"})\nexport default class CounterServiceTest {\n  async testCounts() {\n    Assert.isTrue(CHECK, 'counted');\n  }\n}\n",
            named: "'CounterService.total' !== ''",
            called: "this.construct(CounterService).total() === 2",
        },
        Self {
            extension: "py",
            program: "python3",
            method: "total",
            case: "test_counts",
            service: "@service\nclass CounterService:\n    def total(self):\n        return 2\n",
            setup: "@TestSetup\nclass CounterTestSetup:\n    @staticmethod\n    def configure(execution):\n        return {}\n",
            unit: "@Test(CounterTestSetup, {\"partition\":\"tests\"})\nclass CounterServiceTest:\n    async def test_counts(self):\n        Assert.is_true(CHECK, 'counted')\n",
            named: "'CounterService.total' != ''",
            called: "CounterService().total() == 2",
        },
        Self {
            extension: "rb",
            program: "ruby",
            method: "total",
            case: "test_counts",
            service: "#[Service]\nclass CounterService\n  def total\n    2\n  end\nend\n",
            setup: "#[TestSetup]\nclass CounterTestSetup\n  def self.configure(execution)\n    {}\n  end\nend\n",
            unit: "#[Test(CounterTestSetup, {\"partition\":\"tests\"})]\nclass CounterServiceTest\n  def test_counts\n    Assert.is_true(CHECK, 'counted')\n  end\nend\n",
            named: "'CounterService.total' != ''",
            called: "construct(CounterService).total == 2",
        },
        Self {
            extension: "php",
            program: "php-cgi",
            method: "total",
            case: "testCounts",
            service: "<?php\n#[Service]\nclass CounterService {\n    public function total(): int { return 2; }\n}\n",
            setup: "<?php\n#[TestSetup]\nclass CounterTestSetup {\n    public static function configure($execution) { return []; }\n}\n",
            unit: "<?php\n#[Test(CounterTestSetup::class, {\"partition\":\"tests\"})]\nclass CounterServiceTest {\n    public function testCounts(): void {\n        Assert::isTrue(CHECK, 'counted');\n    }\n}\n",
            named: "'CounterService.total' !== ''",
            called: "(new CounterService())->total() === 2",
        },
        Self {
            extension: "java",
            program: "javac",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n    int total() {\n        return 2;\n    }\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) {\n        return new Behaviors.Configuration(java.util.Map.of(), java.util.Map.of(), java.util.Map.of(), null, null);\n    }\n}\n",
            unit: "@Test(CounterTestSetup.class, {\"partition\":\"tests\"})\nclass CounterServiceTest {\n    void testCounts() {\n        Assert.isTrue(CHECK, \"counted\");\n    }\n}\n",
            named: "!\"CounterService.total\".isEmpty()",
            called: "new CounterService().total() == 2",
        },
        Self {
            extension: "kt",
            program: "kotlinc",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n    fun total(): Int = 2\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n    companion object {\n        fun configure(execution: Behaviors.Execution): Behaviors.Configuration = Behaviors.Configuration()\n    }\n}\n",
            unit: "@Test(CounterTestSetup::class, {\"partition\":\"tests\"})\nclass CounterServiceTest {\n    fun testCounts() {\n        Assert.isTrue(CHECK, \"counted\")\n    }\n}\n",
            named: "\"CounterService.total\".isNotEmpty()",
            called: "CounterService().total() == 2",
        },
        Self {
            extension: "cs",
            program: "dotnet",
            method: "Total",
            case: "testCounts",
            service: "[Service]\nclass CounterService {\n    public int Total() { return 2; }\n}\n",
            setup: "[TestSetup]\npublic sealed class CounterTestSetup {\n    public static BehaviorAdapters configure(BehaviorExecution execution) { return new BehaviorAdapters(); }\n}\n",
            unit: "[Test(typeof(CounterTestSetup), {\"partition\":\"tests\"})]\nsealed class CounterServiceTest {\n    void testCounts() {\n        Assert.isTrue(CHECK, \"counted\");\n    }\n}\n",
            named: "\"CounterService.Total\" != \"\"",
            called: "new CounterService().Total() == 2",
        },
        Self {
            extension: "rs",
            program: "cargo",
            method: "total",
            case: "testCounts",
            service: "#[Service]\nstruct CounterService {}\nimpl CounterService {\n    fn new() -> Self { Self {} }\n    fn total(&self) -> i32 { 2 }\n}\n",
            setup: "#[TestSetup]\nstruct CounterTestSetup {}\nimpl CounterTestSetup {\n    fn configure(_execution: &BehaviorExecution) -> BehaviorResult<BehaviorConfiguration> {\n        Ok(BehaviorConfiguration::default())\n    }\n}\n",
            unit: "#[Test(CounterTestSetup, {\"partition\":\"tests\"})]\nstruct CounterServiceTest { behaviors: std::cell::RefCell<Option<BehaviorContext>> }\nimpl CounterServiceTest {\n    fn new() -> Self { Self { behaviors: std::cell::RefCell::new(None) } }\n    fn testCounts(&self) {\n        Assert::is_true_with_message(CHECK, \"counted\");\n    }\n}\n",
            named: "!\"CounterService.total\".is_empty()",
            called: "CounterService::new().total() == 2",
        },
        Self {
            extension: "go",
            program: "go",
            method: "Total",
            case: "TestCounts",
            service: "// @Service\ntype CounterService struct{}\n\nfunc (service *CounterService) Total() int {\n\treturn 2\n}\n",
            setup: "// @TestSetup\ntype CounterTestSetup struct{}\n\nfunc (CounterTestSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {\n\treturn NewBehaviorConfiguration(), nil\n}\n",
            unit: "// @Test(CounterTestSetup, {\"partition\":\"tests\"})\ntype CounterServiceTest struct {\n\tbehaviors *BehaviorContext\n}\n\nfunc (test *CounterServiceTest) TestCounts() {\n\tAssert.IsTrue(CHECK, \"counted\")\n}\n",
            named: "len(\"CounterService.Total\") > 0",
            called: "(&CounterService{}).Total() == 2",
        },
        Self {
            extension: "dart",
            program: "dart",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n  int total() => 2;\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n  static BehaviorAdapters configure(BehaviorExecution execution) {\n    return BehaviorAdapters();\n  }\n}\n",
            unit: "@Test(CounterTestSetup, {\"partition\":\"tests\"})\nclass CounterServiceTest {\n  Future<void> testCounts() async {\n    Assert.isTrue(CHECK, 'counted');\n  }\n}\n",
            named: "'CounterService.total'.isNotEmpty",
            called: "CounterService().total() == 2",
        },
        Self {
            extension: "groovy",
            program: "groovyc",
            method: "total",
            case: "testCounts",
            service: "@Service\nclass CounterService {\n    int total() {\n        return 2\n    }\n}\n",
            setup: "@TestSetup\nclass CounterTestSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) {\n        return new Behaviors.Configuration([:], [:], [:], null, null)\n    }\n}\n",
            unit: "@Test(CounterTestSetup.class, {\"partition\":\"tests\"})\nclass CounterServiceTest {\n    void testCounts() {\n        Assert.isTrue(CHECK, 'counted')\n    }\n}\n",
            named: "!'CounterService.total'.isEmpty()",
            called: "new CounterService().total() == 2",
        },
        Self {
            extension: "hpp",
            program: "clang++",
            method: "total",
            case: "testCounts",
            service: "#pragma once\n\nclass [[Service]] CounterService {\npublic:\n    int total() { return 2; }\n};\n",
            setup: "#pragma once\n\nclass [[TestSetup]] CounterTestSetup {\npublic:\n    static BehaviorAdapters configure(const BehaviorExecution&) {\n        return BehaviorAdapters();\n    }\n};\n",
            unit: "#pragma once\n\nclass [[Test(CounterTestSetup, {\"partition\":\"tests\"})]] CounterServiceTest {\npublic:\n    BehaviorContext behaviors;\n\n    void testCounts() {\n        Assert::isTrue(CHECK, \"counted\");\n    }\n};\n",
            named: "!std::string(\"CounterService.total\").empty()",
            called: "construct<CounterService>().total() == 2",
        },
    ];

    fn for_extension(extension: &str) -> &'static Self {
        Self::CASES
            .iter()
            .find(|case| case.extension == extension)
            .unwrap_or_else(|| panic!("no named-method case for {extension}"))
    }

    fn write(&self, project: &CoverageProject, check: &str) -> Result<(), Box<dyn Error>> {
        let extension = self.extension;
        project.write(
            &format!("server/services/CounterService.{extension}"),
            self.service,
        )?;
        project.write(
            &format!("server/tests/CounterTestSetup.{extension}"),
            self.setup,
        )?;
        project.write(
            &format!("server/tests/CounterServiceTest.{extension}"),
            &self.unit.replace(Self::CHECK, check),
        )
    }

    fn check(&self) -> Result<(), Box<dyn Error>> {
        if !CoverageProject::available(self.program) {
            eprintln!(
                "skipping server {}: {} is unavailable",
                self.extension, self.program
            );
            return Ok(());
        }
        let label = format!("server {}", self.extension);
        let project = CoverageProject::with_controller_units(self.extension)?;
        project.write(Self::SETTINGS_PATH, Self::SETTINGS)?;
        self.write(&project, self.named)?;
        let missing = format!("missing  {}", self.method);
        project.fails_with(&label, &[missing.as_str(), Self::MISSING_CODE])?;
        self.write(&project, self.called)?;
        let first = format!(
            "called   {} (first by CounterServiceTest.{})",
            self.method, self.case
        );
        project.passes_with(&label, &[first.as_str()])
    }
}

fn named_method_fails_and_called_method_passes(extension: &str) {
    NamedMethod::for_extension(extension)
        .check()
        .unwrap_or_else(|error| panic!("{error}"));
}

one_test_per_case!(
    a_method_a_case_only_names_fails_coverage_and_a_called_method_passes,
    named_method_fails_and_called_method_passes,
    all NamedMethod::CASES.map(|case| case.extension),
    [
        javascript => "js",
        typescript => "ts",
        python => "py",
        ruby => "rb",
        php => "php",
        java => "java",
        kotlin => "kt",
        csharp => "cs",
        rust => "rs",
        go => "go",
        dart => "dart",
        groovy => "groovy",
        cpp => "hpp",
    ]
);
