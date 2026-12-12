#![allow(clippy::expect_used)]
use crate::support::one_test_per_case::one_test_per_case;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use yckr_contracts::{HandlerRequest, HttpMethod};

struct ProofLanguage {
    extension: &'static str,
    program: &'static str,
    flag: &'static str,
    names: [&'static str; 4],
    profiles: &'static str,
    settings: &'static str,
    setup: &'static str,
    unit: &'static str,
}

impl ProofLanguage {
    const SETTINGS_WAIT_FOR_YCKR: [&'static str; 0] = [];
    const CAMEL_NAMES: [&'static str; 4] = [
        "testStartsWithANewContext",
        "testStartsWithANewContextAgain",
        "testTakesEachInput[1]",
        "testTakesEachInput[2]",
    ];
    const SNAKE_NAMES: [&'static str; 4] = [
        "test_starts_with_a_new_context",
        "test_starts_with_a_new_context_again",
        "test_takes_each_input[1]",
        "test_takes_each_input[2]",
    ];
    const GO_NAMES: [&'static str; 4] = [
        "TestStartsWithANewContext",
        "TestStartsWithANewContextAgain",
        "TestTakesEachInput[1]",
        "TestTakesEachInput[2]",
    ];
    const LANGUAGES: [Self; 15] = [
        Self {
            extension: "js",
            program: "node",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
  static configure() { return {}; }
}
"#,
            unit: r#"@Test(ProofTestSetup)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
export default class ProofServiceTest {
  static contexts = [];

  async testStartsWithANewContext() {
    Assert.isTrue(!ProofServiceTest.contexts.includes(this.behaviors), 'a new context');
    ProofServiceTest.contexts.push(this.behaviors);
  }

  async testStartsWithANewContextAgain() {
    Assert.isTrue(!ProofServiceTest.contexts.includes(this.behaviors), 'a new context');
    ProofServiceTest.contexts.push(this.behaviors);
  }

  @ValueSource([1, 2])
  async testTakesEachInput(value) {
    Assert.isTrue(value > 0, 'a positive input');
  }
}
"#,
        },
        Self {
            extension: "ts",
            program: "bun",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
  static configure() { return {}; }
}
"#,
            unit: r#"@Test(ProofTestSetup)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
export default class ProofServiceTest {
  static contexts: unknown[] = [];

  async testStartsWithANewContext() {
    Assert.isTrue(!ProofServiceTest.contexts.includes(this.behaviors), 'a new context');
    ProofServiceTest.contexts.push(this.behaviors);
  }

  async testStartsWithANewContextAgain() {
    Assert.isTrue(!ProofServiceTest.contexts.includes(this.behaviors), 'a new context');
    ProofServiceTest.contexts.push(this.behaviors);
  }

  @ValueSource([1, 2])
  async testTakesEachInput(value: number) {
    Assert.isTrue(value > 0, 'a positive input');
  }
}
"#,
        },
        Self {
            extension: "py",
            program: "python3",
            flag: "--version",
            names: Self::SNAKE_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@when_profile("test")
@when_setting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup:
    @staticmethod
    def configure(execution):
        return {}
"#,
            unit: r#"@Test(ProofTestSetup)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
class ProofServiceTest:
    contexts = []

    async def test_starts_with_a_new_context(self):
        Assert.is_true(all(seen is not self.behaviors for seen in ProofServiceTest.contexts), 'a new context')
        ProofServiceTest.contexts.append(self.behaviors)

    async def test_starts_with_a_new_context_again(self):
        Assert.is_true(all(seen is not self.behaviors for seen in ProofServiceTest.contexts), 'a new context')
        ProofServiceTest.contexts.append(self.behaviors)

    @ValueSource([1, 2])
    async def test_takes_each_input(self, value):
        Assert.is_true(value > 0, 'a positive input')
"#,
        },
        Self {
            extension: "php",
            program: "php-cgi",
            flag: "-v",
            names: Self::CAMEL_NAMES,
            profiles: r#"#[UseProfiles("test")]
"#,
            settings: r#"#[TestSettings({"yon.proof.mode":"on"})]
"#,
            setup: r#"<?php
#[TestSetup]
#[WhenProfile("test")]
#[WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})]
class ProofTestSetup {
    public static function configure($execution) { return []; }
}
"#,
            unit: r#"<?php
#[Test(ProofTestSetup::class)]
#[UseProfiles("test")]
#[TestSettings({"yon.proof.mode":"on"})]
#[FreshStart]
class ProofServiceTest {
    public static array $contexts = [];

    public function testStartsWithANewContext(): void {
        Assert::isTrue(!in_array($this->behaviors, self::$contexts, true), 'a new context');
        self::$contexts[] = $this->behaviors;
    }

    public function testStartsWithANewContextAgain(): void {
        Assert::isTrue(!in_array($this->behaviors, self::$contexts, true), 'a new context');
        self::$contexts[] = $this->behaviors;
    }

    #[ValueSource([1, 2])]
    public function testTakesEachInput(int $value): void {
        Assert::isTrue($value > 0, 'a positive input');
    }
}
"#,
        },
        Self {
            extension: "java",
            program: "javac",
            flag: "-version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
    static Behaviors.Configuration configure(Behaviors.Execution execution) {
        return new Behaviors.Configuration(java.util.Map.of(), java.util.Map.of(), java.util.Map.of(), null, null);
    }
}
"#,
            unit: r#"@Test(ProofTestSetup.class)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
class ProofServiceTest {
    static java.util.List<Object> contexts = new java.util.ArrayList<>();

    void testStartsWithANewContext() {
        Assert.isTrue(contexts.stream().noneMatch(seen -> seen == behaviors), "a new context");
        contexts.add(behaviors);
    }

    void testStartsWithANewContextAgain() {
        Assert.isTrue(contexts.stream().noneMatch(seen -> seen == behaviors), "a new context");
        contexts.add(behaviors);
    }

    @ValueSource([1, 2])
    void testTakesEachInput(int value) {
        Assert.isTrue(value > 0, "a positive input");
    }
}
"#,
        },
        Self {
            extension: "groovy",
            program: "groovyc",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
    static Behaviors.Configuration configure(Behaviors.Execution execution) {
        return new Behaviors.Configuration([:], [:], [:], null, null)
    }
}
"#,
            unit: r#"@Test(ProofTestSetup.class)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
class ProofServiceTest {
    static List contexts = []

    void testStartsWithANewContext() {
        Assert.isTrue(!contexts.any { it.is(behaviors) }, 'a new context')
        contexts.add(behaviors)
    }

    void testStartsWithANewContextAgain() {
        Assert.isTrue(!contexts.any { it.is(behaviors) }, 'a new context')
        contexts.add(behaviors)
    }

    @ValueSource([1, 2])
    void testTakesEachInput(int value) {
        Assert.isTrue(value > 0, 'a positive input')
    }
}
"#,
        },
        Self {
            extension: "kt",
            program: "kotlinc",
            flag: "-version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
    companion object {
        fun configure(execution: Behaviors.Execution): Behaviors.Configuration = Behaviors.Configuration()
    }
}
"#,
            unit: r#"@Test(ProofTestSetup::class)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
class ProofServiceTest {
    companion object {
        val contexts = mutableListOf<Any?>()
    }

    fun testStartsWithANewContext() {
        Assert.isTrue(contexts.none { it === behaviors }, "a new context")
        contexts.add(behaviors)
    }

    fun testStartsWithANewContextAgain() {
        Assert.isTrue(contexts.none { it === behaviors }, "a new context")
        contexts.add(behaviors)
    }

    @ValueSource([1, 2])
    fun testTakesEachInput(value: Int) {
        Assert.isTrue(value > 0, "a positive input")
    }
}
"#,
        },
        Self {
            extension: "cs",
            program: "dotnet",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"[UseProfiles("test")]
"#,
            settings: r#"[TestSettings({"yon.proof.mode":"on"})]
"#,
            setup: r#"[TestSetup]
[WhenProfile("test")]
[WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})]
public sealed class ProofTestSetup {
    public static BehaviorAdapters configure(BehaviorExecution execution) { return new BehaviorAdapters(); }
}
"#,
            unit: r#"[Test(typeof(ProofTestSetup))]
[UseProfiles("test")]
[TestSettings({"yon.proof.mode":"on"})]
[FreshStart]
sealed class ProofServiceTest {
    static System.Collections.Generic.List<object> contexts = new System.Collections.Generic.List<object>();

    void testStartsWithANewContext() {
        Assert.isTrue(!contexts.Exists(seen => ReferenceEquals(seen, this.behaviors)), "a new context");
        contexts.Add(this.behaviors);
    }

    void testStartsWithANewContextAgain() {
        Assert.isTrue(!contexts.Exists(seen => ReferenceEquals(seen, this.behaviors)), "a new context");
        contexts.Add(this.behaviors);
    }

    [ValueSource([1, 2])]
    void testTakesEachInput(int value) {
        Assert.isTrue(value > 0, "a positive input");
    }
}
"#,
        },
        Self {
            extension: "fs",
            program: "dotnet",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"[<UseProfiles("test")>]
"#,
            settings: r#"[<TestSettings({"yon.proof.mode":"on"})>]
"#,
            setup: r#"[<TestSetup>]
[<WhenProfile("test")>]
[<WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})>]
type ProofTestSetup() =
    static member configure(execution: BehaviorExecution) : BehaviorAdapters =
        BehaviorAdapters()
"#,
            unit: r#"[<Test(typeof<ProofTestSetup>)>]
[<UseProfiles("test")>]
[<TestSettings({"yon.proof.mode":"on"})>]
[<FreshStart>]
type ProofServiceTest() =
    static let contexts = System.Collections.Generic.List<obj>()

    member this.testStartsWithANewContext() : unit =
        Assert.isTrue(not (contexts.Exists(fun seen -> obj.ReferenceEquals(seen, this.behaviors))), "a new context")
        contexts.Add(box this.behaviors)

    member this.testStartsWithANewContextAgain() : unit =
        Assert.isTrue(not (contexts.Exists(fun seen -> obj.ReferenceEquals(seen, this.behaviors))), "a new context")
        contexts.Add(box this.behaviors)

    [<ValueSource([1, 2])>]
    member this.testTakesEachInput(value: int) : unit =
        Assert.isTrue(value > 0, "a positive input")
"#,
        },
        Self {
            extension: "dart",
            program: "dart",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"@UseProfiles("test")
"#,
            settings: r#"@TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"@TestSetup
@WhenProfile("test")
@WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
class ProofTestSetup {
  static BehaviorAdapters configure(BehaviorExecution execution) {
    return BehaviorAdapters();
  }
}
"#,
            unit: r#"@Test(ProofTestSetup)
@UseProfiles("test")
@TestSettings({"yon.proof.mode":"on"})
@FreshStart
class ProofServiceTest {
  static final List<Object?> contexts = [];

  Future<void> testStartsWithANewContext() async {
    Assert.isTrue(!contexts.any((seen) => identical(seen, behaviors)), 'a new context');
    contexts.add(behaviors);
  }

  Future<void> testStartsWithANewContextAgain() async {
    Assert.isTrue(!contexts.any((seen) => identical(seen, behaviors)), 'a new context');
    contexts.add(behaviors);
  }

  @ValueSource([1, 2])
  Future<void> testTakesEachInput(int value) async {
    Assert.isTrue(value > 0, 'a positive input');
  }
}
"#,
        },
        Self {
            extension: "rs",
            program: "rustc",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#"#[UseProfiles("test")]
"#,
            settings: r#"#[TestSettings({"yon.proof.mode":"on"})]
"#,
            setup: r#"#[TestSetup]
#[WhenProfile("test")]
#[WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})]
struct ProofTestSetup {}
impl ProofTestSetup {
    fn configure(_execution: &BehaviorExecution) -> BehaviorResult<BehaviorConfiguration> { Ok(BehaviorConfiguration::default()) }
}
"#,
            unit: r#"#[Test(ProofTestSetup)]
#[UseProfiles("test")]
#[TestSettings({"yon.proof.mode":"on"})]
#[FreshStart]
struct ProofServiceTest {
    behaviors: std::cell::RefCell<Option<BehaviorContext>>,
    contexts: std::cell::RefCell<Vec<BehaviorContext>>,
}
impl ProofServiceTest {
    fn new() -> Self { Self { behaviors: std::cell::RefCell::new(None), contexts: std::cell::RefCell::new(Vec::new()) } }
    fn keep_a_new_context(&self) {
        let current = self.behaviors.borrow().clone().expect("the case has a context");
        let seen = self.contexts.borrow().iter().any(|context| std::sync::Arc::ptr_eq(&context.0, &current.0));
        Assert::is_true_with_message(!seen, "a new context");
        self.contexts.borrow_mut().push(current);
    }
    fn testStartsWithANewContext(&self) {
        self.keep_a_new_context();
    }
    fn testStartsWithANewContextAgain(&self) {
        self.keep_a_new_context();
    }
    #[ValueSource([1, 2])]
    fn testTakesEachInput(&self, value: i64) {
        Assert::is_true_with_message(value > 0, "a positive input");
    }
}
"#,
        },
        Self {
            extension: "go",
            program: "go",
            flag: "version",
            names: Self::GO_NAMES,
            profiles: r#"// @UseProfiles("test")
"#,
            settings: r#"// @TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"// @TestSetup
// @WhenProfile("test")
// @WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
type ProofTestSetup struct{}

func (ProofTestSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {
	return NewBehaviorConfiguration(), nil
}
"#,
            unit: r#"// @Test(ProofTestSetup)
// @UseProfiles("test")
// @TestSettings({"yon.proof.mode":"on"})
// @FreshStart
type ProofServiceTest struct {
	behaviors *BehaviorContext
	contexts  []*BehaviorContext
}

func (test *ProofServiceTest) keepANewContext() {
	for _, seen := range test.contexts {
		Assert.IsTrue(seen != test.behaviors, "a new context")
	}
	test.contexts = append(test.contexts, test.behaviors)
}

func (test *ProofServiceTest) TestStartsWithANewContext() {
	test.keepANewContext()
}

func (test *ProofServiceTest) TestStartsWithANewContextAgain() {
	test.keepANewContext()
}

// @ValueSource([1, 2])
func (test *ProofServiceTest) TestTakesEachInput(value int) {
	Assert.IsTrue(value > 0, "a positive input")
}
"#,
        },
        Self {
            extension: "rb",
            program: "ruby",
            flag: "--version",
            names: Self::SNAKE_NAMES,
            profiles: r#"#[UseProfiles("test")]
"#,
            settings: r#"#[TestSettings({"yon.proof.mode":"on"})]
"#,
            setup: r#"#[TestSetup]
#[WhenProfile("test")]
#[WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})]
class ProofTestSetup
  def self.configure(execution)
    {}
  end
end
"#,
            unit: r#"#[Test(ProofTestSetup)]
#[UseProfiles("test")]
#[TestSettings({"yon.proof.mode":"on"})]
#[FreshStart]
class ProofServiceTest
  @@contexts = []

  def test_starts_with_a_new_context
    Assert.is_true(@@contexts.none? { |seen| seen.equal?(@behaviors) }, "a new context")
    @@contexts << @behaviors
  end

  def test_starts_with_a_new_context_again
    Assert.is_true(@@contexts.none? { |seen| seen.equal?(@behaviors) }, "a new context")
    @@contexts << @behaviors
  end

  #[ValueSource([1, 2])]
  def test_takes_each_input(value)
    Assert.is_true(value > 0, "a positive input")
  end
end
"#,
        },
        Self {
            extension: "lua",
            program: "lua",
            flag: "-v",
            names: Self::SNAKE_NAMES,
            profiles: r#"-- @UseProfiles("test")
"#,
            settings: r#"-- @TestSettings({"yon.proof.mode":"on"})
"#,
            setup: r#"-- @TestSetup
-- @WhenProfile("test")
-- @WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})
ProofTestSetup = {}

function ProofTestSetup.configure(execution)
  return {}
end
"#,
            unit: r#"-- @Test(ProofTestSetup)
-- @UseProfiles("test")
-- @TestSettings({"yon.proof.mode":"on"})
-- @FreshStart
ProofServiceTest = {
  contexts = {},
}

function ProofServiceTest:keep_a_new_context()
  for _, seen in ipairs(ProofServiceTest.contexts) do
    Assert.is_true(seen ~= self.behaviors, "a new context")
  end
  table.insert(ProofServiceTest.contexts, self.behaviors)
end

function ProofServiceTest:test_starts_with_a_new_context()
  self:keep_a_new_context()
end

function ProofServiceTest:test_starts_with_a_new_context_again()
  self:keep_a_new_context()
end

-- @ValueSource([1, 2])
function ProofServiceTest:test_takes_each_input(value)
  Assert.is_true(value > 0, "a positive input")
end
"#,
        },
        Self {
            extension: "hpp",
            program: "clang++",
            flag: "--version",
            names: Self::CAMEL_NAMES,
            profiles: r#", UseProfiles("test")"#,
            settings: r#", TestSettings({"yon.proof.mode":"on"})"#,
            setup: r#"#pragma once

class [[TestSetup, WhenProfile("test"), WhenSetting({"name":"proof.mode","havingValue":"on","matchIfMissing":false})]] ProofTestSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution&) {
        return BehaviorAdapters();
    }
};
"#,
            unit: r#"#pragma once

class [[Test(ProofTestSetup), UseProfiles("test"), TestSettings({"yon.proof.mode":"on"}), FreshStart]] ProofServiceTest {
public:
    BehaviorContext behaviors;

    void testStartsWithANewContext() {
        Assert::equals(std::vector<std::string>{"test"}, behaviors.profiles());
    }

    void testStartsWithANewContextAgain() {
        Assert::equals(std::vector<std::string>{"test"}, behaviors.profiles());
    }

    [[ValueSource([1, 2])]]
    void testTakesEachInput(int value) {
        Assert::isTrue(value > 0);
    }
};
"#,
        },
    ];
    fn named(extension: &str) -> &'static Self {
        Self::LANGUAGES
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no proof language uses .{extension}"))
    }

    fn extensions() -> Vec<&'static str> {
        Self::LANGUAGES
            .iter()
            .map(|language| language.extension)
            .collect()
    }

    fn settings_extensions() -> Vec<&'static str> {
        Self::extensions()
            .into_iter()
            .filter(|extension| !Self::SETTINGS_WAIT_FOR_YCKR.contains(extension))
            .collect()
    }

    fn available(&self) -> bool {
        let found = crate::support::program_probe::ProgramProbe::answers(self.program, self.flag);
        let available = crate::support::toolchain::Toolchain::checked(self.program, found);
        if !available {
            eprintln!(
                "skipping {}: {} is unavailable",
                self.extension, self.program
            );
        }
        available
    }

    fn write(root: &std::path::Path, relative: &str, source: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directories");
        std::fs::write(path, source).expect("source");
    }

    fn project(&self) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        let extension = self.extension;
        Self::write(
            root.path(),
            &format!("server/tests/ProofTestSetup.{extension}"),
            self.setup,
        );
        for (name, unit) in self.units() {
            Self::write(
                root.path(),
                &format!("server/tests/{name}.{extension}"),
                &unit,
            );
        }
        root
    }

    fn units(&self) -> [(&'static str, String); 3] {
        let unit = self.unit.to_owned();
        let without_profiles = unit
            .replace(self.profiles, "")
            .replace("ProofServiceTest", "NoProfileTest");
        let without_settings = unit
            .replace(self.settings, "")
            .replace("ProofServiceTest", "NoSettingTest");
        [
            ("ProofServiceTest", unit),
            ("NoProfileTest", without_profiles),
            ("NoSettingTest", without_settings),
        ]
    }

    fn check(&self, name: &str, outcome: Result<Vec<MarkerCase>, String>) {
        let label = format!("yon {} {name}", self.extension);
        if name != "ProofServiceTest" {
            MarkerProof::check_inactive(&label, outcome);
            return;
        }
        let cases = outcome.unwrap_or_else(|error| panic!("{label}: {error}"));
        let names: Vec<&str> = cases.iter().map(|case| case.name.as_str()).collect();
        assert_eq!(names, self.names, "{label}: {cases:?}");
        for case in &cases {
            assert!(case.passed, "{label} {}: {}", case.name, case.error);
        }
    }
}

#[derive(Debug)]
struct MarkerCase {
    name: String,
    passed: bool,
    error: String,
}

struct MarkerProof;

impl MarkerProof {
    const INACTIVE: [&'static str; 3] = ["inactive", "Inactive", "exited unsuccessfully"];
    const ASYNC_SETUP: &'static str = "[TestSetup]\npublic sealed class AsyncTestSetup {\n    public static BehaviorAdapters configure(BehaviorExecution execution) { return new BehaviorAdapters(); }\n}\n";
    const ASYNC_UNIT: &'static str = "[Test(typeof(AsyncTestSetup))]\npublic sealed class AsyncServiceTest {\n    public async System.Threading.Tasks.Task testFailsAfterAnAwait() {\n        await System.Threading.Tasks.Task.Yield();\n        Assert.equals(1, 2, \"after an await\");\n    }\n\n    public async System.Threading.Tasks.Task testPassesAfterAnAwait() {\n        await System.Threading.Tasks.Task.Yield();\n        Assert.equals(2, 2);\n    }\n}\n";

    fn check_inactive(label: &str, outcome: Result<Vec<MarkerCase>, String>) {
        let errors = match outcome {
            Err(error) => vec![error],
            Ok(cases) => {
                assert!(!cases.is_empty(), "{label}: no case ran");
                assert!(
                    cases.iter().all(|case| !case.passed),
                    "{label}: an inactive TestSetup let a case pass: {cases:?}"
                );
                cases.into_iter().map(|case| case.error).collect()
            }
        };
        for error in errors {
            assert!(
                Self::INACTIVE.iter().any(|text| error.contains(text)),
                "{label}: {error}"
            );
        }
    }

    async fn cases(
        root: &std::path::Path,
        relative: &str,
        extension: &str,
    ) -> Result<Vec<MarkerCase>, String> {
        let source =
            HandlerSource::discover(root, relative).map_err(|error| format!("{error:?}"))?;
        let mut options = HandlerSupervisorOptions::default();
        if extension == "ts" {
            options.runtimes.javascript = "bun".into();
        }
        let supervisor = HandlerSupervisor::new(options).expect("supervisor");
        let response = supervisor
            .invoke(
                &source,
                &HandlerRequest::route("test_unit", "/", HttpMethod::Post),
                &HandlerCancellation::default(),
            )
            .await
            .map_err(|error| format!("{error:?}"))?;
        if let Some(error) = response.error {
            return Err(format!("{error:?}"));
        }
        let body = response.body.expect("body").data;
        let report: serde_json::Value = serde_json::from_str(&body).expect("JSON report");
        Ok(report["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| MarkerCase {
                name: case["name"].as_str().unwrap_or_default().to_owned(),
                passed: case["passed"] == true,
                error: case["error"].as_str().unwrap_or_default().to_owned(),
            })
            .collect())
    }
}

async fn settings_profiles_run_in(extension: &str) {
    let language = ProofLanguage::named(extension);
    if !language.available() {
        return;
    }
    let root = language.project();
    for (name, _) in language.units() {
        let relative = format!("server/tests/{name}.{}", language.extension);
        let outcome = MarkerProof::cases(root.path(), &relative, language.extension).await;
        language.check(name, outcome);
    }
}

one_test_per_case!(
    yon_test_settings_profiles_fresh_start_and_inputs_run_in_every_language,
    async settings_profiles_run_in,
    all ProofLanguage::settings_extensions(),
    [
        javascript => "js",
        typescript => "ts",
        python => "py",
        php => "php",
        java => "java",
        groovy => "groovy",
        kotlin => "kt",
        dart => "dart",
        rust => "rs",
        go => "go",
        ruby => "rb",
        lua => "lua",
        cpp => "hpp",
        csharp => "cs",
        fsharp => "fs",
    ]
);

#[tokio::test]
async fn a_csharp_case_that_fails_after_an_await_is_reported_as_failed() {
    let language = ProofLanguage::named("cs");
    if !language.available() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    ProofLanguage::write(
        root.path(),
        "server/tests/AsyncTestSetup.cs",
        MarkerProof::ASYNC_SETUP,
    );
    let relative = "server/tests/AsyncServiceTest.cs";
    ProofLanguage::write(root.path(), relative, MarkerProof::ASYNC_UNIT);
    let cases = MarkerProof::cases(root.path(), relative, "cs")
        .await
        .unwrap_or_else(|error| panic!("yon: {error}"));
    let outcomes: Vec<(&str, bool)> = cases
        .iter()
        .map(|case| (case.name.as_str(), case.passed))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("testFailsAfterAnAwait", false),
            ("testPassesAfterAnAwait", true),
        ],
        "yon: {cases:?}"
    );
    assert!(
        cases[0].error.starts_with("after an await"),
        "yon: {cases:?}"
    );
}
