use crate::Failure;
use crate::KyckrCode;
use std::collections::HashMap;
use std::fmt::Write as _;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::unicode_name::UnicodeName;

#[cfg(test)]
mod csharp_browser_members_tests;
mod csharp_task_answer;
mod csharp_task_members;
#[cfg(test)]
mod csharp_task_model_tests;
mod csharp_task_result;
mod csharp_task_shape;
mod fsharp_task_members;
pub(crate) use csharp_task_answer::CsharpTaskAnswer;
pub(crate) use csharp_task_members::CsharpTaskMembers;
pub(crate) use csharp_task_result::CsharpTaskResult;
pub(crate) use fsharp_task_members::FsharpTaskMembers;
mod kotlin_members;
#[cfg(test)]
mod kotlin_members_tests;
pub(crate) use kotlin_members::KotlinMembers;
pub(crate) use yckr_core::kotlin_header::KotlinHeader;
pub(crate) use yckr_core::kotlin_member::KotlinMember;
mod rust_model_type;

pub(crate) use rust_model_type::{RustModelType, RustModelTypeExt};
use yckr_core::class_table::{class_table, csharp_required_members};
use yckr_core::companion_converters::{
    csharp_converter, kotlin_constructor, kotlin_value, swift_constructor,
};
use yckr_core::companion_failures::{
    authored_table, exposes_nothing, missing_constructor, missing_type, unnamed_service,
};
use yckr_core::companion_language::CompanionLanguage;
pub(crate) use yckr_core::companion_names::camel_case;
use yckr_core::companion_syntax::*;
pub(crate) use yckr_core::csharp_model_type::CsharpModelType;
use yckr_core::declared_service::declared_service;
use yckr_core::declares_table::declares_table;
pub(crate) use yckr_core::lower_first::lower_first;
use yckr_core::modifiers::Modifiers;
use yckr_core::owner_name::owner_name;
use yckr_core::rust_arguments::rust_arguments;
use yckr_core::rust_collaborators::RustCollaborators;
use yckr_core::rust_construction::RustConstruction;
pub(crate) use yckr_core::rust_graph::RustGraph;
pub(crate) use yckr_core::rust_model_type::{rust_read, rust_write};
use yckr_core::rust_owner_table::{
    rust_owner_table, write_rust_field, write_rust_members, write_rust_method,
};
use yckr_core::rust_task_member::RustTaskMember;

pub(crate) fn owner_table(
    language: CompanionLanguage,
    source: &str,
    source_path: &str,
    excluded: &[String],
    extra: &str,
    needs_all: bool,
) -> Result<String, Failure> {
    let source = yckr_core::without_bom::without_bom(source);
    if declares_table(language, source) {
        return Err(authored_table(source_path));
    }
    if language == CompanionLanguage::Rust {
        return rust_owner_table(source, source_path, excluded, extra, needs_all);
    }
    class_owner_table(language, source, source_path, excluded, extra, needs_all)
}

pub(crate) fn with_required_constructor(
    language: CompanionLanguage,
    source: &str,
    source_path: &str,
    needs_all: bool,
) -> String {
    let source = yckr_core::without_bom::without_bom(source);
    let wanted = declared_service(source_path, source);
    let Some((name, body)) = class_body_named(source, wanted.as_deref()) else {
        return source.to_owned();
    };
    let fields = constructed_fields(source, source_path, &name, needs_all);
    if fields.is_empty() {
        return source.to_owned();
    }
    let constructor = match language {
        CompanionLanguage::Swift => swift_constructor(&fields),
        CompanionLanguage::Kotlin => kotlin_constructor(&fields),
        CompanionLanguage::CSharp | CompanionLanguage::CSharpBrowser | CompanionLanguage::Rust => {
            return source.to_owned();
        }
    };
    let body_end = body.as_ptr() as usize - source.as_ptr() as usize + body.len();
    format!(
        "{}{constructor}{}",
        &source[..body_end],
        &source[body_end..]
    )
}

fn constructed_fields(
    source: &str,
    source_path: &str,
    class: &str,
    needs_all: bool,
) -> Vec<(String, String)> {
    let fields = crate::template::required_fields::RequiredFields::constructed(
        std::path::Path::new(source_path),
        source,
        class,
    );
    fields
        .into_iter()
        .filter(|(_, kind)| {
            yckr_core::constructor_field_policy::ConstructorFieldPolicy::accepts(
                source_path,
                kind,
                needs_all,
            )
        })
        .collect()
}

fn class_owner_table(
    language: CompanionLanguage,
    source: &str,
    source_path: &str,
    excluded: &[String],
    extra: &str,
    needs_all: bool,
) -> Result<String, Failure> {
    let wanted = declared_service(source_path, source);
    let Some((name, body)) = class_body_named(source, wanted.as_deref()) else {
        return Err(unnamed_service(source_path, wanted.as_deref(), "class"));
    };
    let constructs = !constructed_fields(source, source_path, &name, needs_all).is_empty();
    let members = members(language, body, source_path)?;
    let mut entries = String::new();
    for member in &members {
        if excluded.contains(&member.name) {
            continue;
        }
        entries.push_str(&entry(language, member));
    }
    entries.push_str(extra);
    if entries.trim().is_empty() {
        return Err(exposes_nothing(source_path, &name));
    }
    let required = if matches!(
        language,
        CompanionLanguage::CSharp | CompanionLanguage::CSharpBrowser
    ) {
        csharp_required_members(body)
    } else {
        Vec::new()
    };
    Ok(class_table(
        language, &name, &entries, &required, constructs,
    ))
}

use yckr_core::companion_member::*;

mod tests {
    #![allow(clippy::expect_used)]

    use super::{CompanionLanguage, RustGraph, owner_name, owner_table, typed_parameters};
    use crate::Failure;

    struct Sources;

    impl Sources {
        const UNIT_STRUCT: &str = "pub struct Probe;\n\n\
             impl Probe {\n\
             \x20   pub fn new() -> Self { Self }\n\
             \x20   pub fn start(&self) -> String {\n\
             \x20       std::thread::spawn(|| {\n\
             \x20           1 + 1\n\
             \x20       });\n\
             \x20       String::from(\"started\")\n\
             \x20   }\n\
             }\n";

        const SWIFT_COMPANION: &str = "final class CompanionService {\n  var count: Int = 6\n  \
                 let runtime = \"Swift\"\n\n  func doubled() -> Int { count * 2 }\n}\n";

        const KOTLIN_COMPANION: &str = "class CompanionService {\n  var count: Int = 6\n  \
                 val runtime: String = \"Kotlin\"\n\n  fun doubled(): Int = count * 2\n}\n";

        const CSHARP_COMPANION: &str = "public class Companion\n{\n  public int Count = 6;\n  \
                 public string Runtime => \"C#\";\n\n  public int Doubled() => Count * 2;\n}\n";

        const RUST_COMPANION: &str = "pub struct CompanionService {\n  pub count: i32,\n  pub runtime: &'static str,\n}\n\n\
                 impl CompanionService {\n  pub fn new() -> Self {\n    \
                 Self { count: 6, runtime: \"Rust\" }\n  }\n\n  \
                 pub fn doubled(&self) -> i32 {\n    self.count * 2\n  }\n}\n";

        const PLATFORM_WIDTH_FIELD: &str = "pub struct CompanionService {\n    pub cores: usize,\n}\n\n\
             impl CompanionService {\n    pub fn new() -> Self {\n        \
             Self { cores: 1 }\n    }\n}\n";

        const SWIFT_PRIVATE_MEMBER: &str = "final class CompanionService {\n  private let secret = \"x\"\n  let runtime = \"Swift\"\n}\n";

        const KOTLIN_PRIVATE_MEMBER: &str = "class CompanionService {\n  private val secret = \"x\"\n  val runtime = \"Kotlin\"\n}\n";

        const CSHARP_PRIVATE_MEMBER: &str = "public class Companion\n{\n  private string Secret => \"x\";\n  \
                 public string Runtime => \"C#\";\n}\n";

        const SWIFT_CLASS: &str = "final class CompanionService {\n    var count: Int = 6\n    \
             let label: String = \"a\"\n    var behaviors: BehaviorContext!\n    let clock = Clock()\n    \
             func doubled() -> Int { count * 2 }\n}\n";

        const RUST_ARGUMENTS: &str = "#[derive(Default)]\nstruct DrawerService {\n    open: bool,\n}\n\n\
             impl DrawerService {\n    pub fn dismiss(&mut self, key: &str, times: u8) {}\n    \
             pub fn keep(&self, value: TacValue) -> TacValue { value }\n    \
             pub fn hidden(&self, inner: std::path::PathBuf) {}\n    \
             fn private_note(&self) {}\n}\n";

        const RUST_FALLIBLE: &str = "#[derive(Default)]\nstruct NotesService {\n    text: String,\n}\n\n\
             impl NotesService {\n    pub fn remember(&mut self, text: String) -> BehaviorResult<()> { self.text = text; Ok(()) }\n    \
             pub async fn recall(&mut self) -> BehaviorResult<()> { Ok(()) }\n}\n";

        const RUST_BINDINGS: &str = "let a0 = { let value = arguments.next().unwrap_or(TacValue::Null); value.as_text() }; let a1 = { let value = arguments.next().unwrap_or(TacValue::Null); value.as_int() as u8 }; ";

        const CSHARP_ARGUMENTS: &str = "public class DrawerService\n{\n    public object Entries;\n    \
             public string Dismiss(string key, int times) => key;\n    \
             public void Hidden(System.IO.Stream inner) { }\n}\n";

        const CSHARP_BEHAVIOR_SERVICE: &str = "public sealed class NotesService {\n    \
             public BehaviorContext behaviors;\n    public int reads = 0;\n    \
             public async System.Threading.Tasks.Task<BehaviorJSON> find(BehaviorJSON key) { return key; }\n    \
             public Task forget(BehaviorJSON key) { return Task.CompletedTask; }\n    \
             public BehaviorJSON label() { return null; }\n}\n";

        const RUST_BEHAVIOR_AND_MODEL_SERVICE: &str = "struct NotesService {\n    behaviors: BehaviorContext,\n    \
             last: BehaviorValue,\n    product: Product,\n}\n\n\
             impl NotesService {\n    fn new() -> Self { todo!() }\n\n    \
             #[Cached]\n    fn find(&self, key: BehaviorValue) -> BehaviorResult<BehaviorValue> { Ok(key) }\n\n    \
             pub fn look(&self, key: String) -> String { key }\n\n    \
             pub fn choose(&mut self, product: Product) {}\n}\n";

        const CSHARP_BEHAVIOR_AND_MODEL_SERVICE: &str = "public sealed class NotesService {\n    \
             public BehaviorSignal signal = new BehaviorSignal();\n    \
             public Product Product = new Product(\"Anvil\");\n    \
             public BehaviorJSON Keep(BehaviorSignal given) { return null; }\n    \
             public void Choose(Product product) { }\n}\n";

        const CSHARP_DISMISS_CALL: &str = "Instance.Dismiss(Convert.ToString((arguments.Length > 0 ? arguments[0] : null)), Convert.ToInt32((arguments.Length > 1 ? arguments[1] : null)))";

        const RUST_STRUCT_WITH_DEFAULT: &str = "pub struct CompanionService {\n    count: i32,\n    label: String,\n}\n\n\
             impl Default for CompanionService {\n    fn default() -> Self {\n        \
             Self { count: 6, label: String::from(\"Rust\") }\n    }\n}\n\n\
             impl CompanionService {\n    pub fn doubled(&self) -> i32 {\n        self.count * 2\n    }\n}\n";

        const RUST_BORROWED_STRING: &str = "pub struct CompanionService {\n    pub runtime: &'static str,\n}\n\n\
             impl Default for CompanionService {\n    fn default() -> Self {\n        \
             Self { runtime: \"Rust\" }\n    }\n}\n";

        const RUST_CONSTRUCTOR: &str = "pub struct CompanionService {\n    pub count: i32,\n}\n\n\
             impl CompanionService {\n    pub fn new() -> Self {\n        \
             Self { count: 6 }\n    }\n}\n";

        const KOTLIN_METHOD_BODY: &str = "class CompanionService {\n    var count: Int = 1\n    \
             fun doubled(): Int {\n        val scratch = count\n        return scratch * 2\n    }\n}\n";

        const RUST_HTTP_CLIENT_SERVICE: &str = "struct CatalogService { catalog: CatalogClient, count: i64 }\n\
             impl CatalogService {\n    fn new() -> Self {\n        \
             Self { catalog: CatalogClient::new(), count: 0 }\n    }\n\n    \
             fn all(&self) -> BehaviorResult<BehaviorValue> {\n        self.catalog.all()\n    }\n\n    \
             pub fn load(&mut self) {\n        self.count = 1;\n    }\n}\n\
             struct CatalogClient { behaviors: BehaviorContext }\n";

        const CSHARP_HTTP_CLIENT_SERVICE: &str = "public class CatalogService {\n    \
             readonly CatalogClient _catalog = new CatalogClient();\n    public int count = 0;\n\n    \
             public async Task Load() { count = 1; }\n    int Delegate() => 1;\n}\n";

        const CSHARP_READ_ONLY_FIELDS: &str = "public class Companion\n{\n    public int Count { get; set; } = 6;\n    \
             public string Label => \"Native\";\n    public readonly int Fixed = 1;\n    \
             public int Reading { get; }\n}\n";
    }

    fn member_table(
        language: CompanionLanguage,
        source: &str,
        path: &str,
    ) -> Result<String, Failure> {
        owner_table(language, source, path, &[], "", false)
    }

    fn rust_member_table(source: &str, path: &str) -> Result<String, Failure> {
        member_table(CompanionLanguage::Rust, source, path)
    }

    fn page_table(language: CompanionLanguage, file_name: &str, source: &str) -> String {
        member_table(language, source, &format!("client/pages/{file_name}")).expect("generated")
    }

    #[test]
    fn a_parameter_annotation_with_json_arguments_leaves_the_parameter_type() {
        let parameters = typed_parameters(
            "@PageDefaults({\"defaultSize\":20,\"sort\":[\"id\"]}) input: Map<String, Any?>): Any?",
        );
        assert_eq!(parameters, ["input: Map<String, Any?>"]);
    }

    #[test]
    fn a_unit_struct_takes_its_members_from_its_impl_alone() {
        let generated =
            rust_member_table(Sources::UNIT_STRUCT, "tac.rs").expect("a unit struct is a struct");
        assert!(generated.contains("\"start\""), "{generated}");
        assert!(
            !generated.contains("\"std\""),
            "a method body was read as fields: {generated}"
        );
    }

    #[test]
    fn every_language_reads_the_same_class_the_same_way() {
        let authored = [
            (
                CompanionLanguage::Swift,
                "tac.swift",
                Sources::SWIFT_COMPANION,
            ),
            (
                CompanionLanguage::Kotlin,
                "tac.kt",
                Sources::KOTLIN_COMPANION,
            ),
            (
                CompanionLanguage::CSharp,
                "tac.cs",
                Sources::CSHARP_COMPANION,
            ),
            (CompanionLanguage::Rust, "tac.rs", Sources::RUST_COMPANION),
        ];
        for (language, file_name, source) in authored {
            let generated = page_table(language, file_name, source);
            for member in ["count", "runtime", "doubled"] {
                assert!(
                    generated.contains(&format!("\"{member}\"")),
                    "{file_name} lost {member}:\n{generated}"
                );
            }
            assert!(!generated.contains("\"new\""), "{file_name}:\n{generated}");
            assert!(
                !generated.contains("\"default\""),
                "{file_name}:\n{generated}"
            );
        }
    }

    #[test]
    fn an_untyped_read_only_field_is_a_field_and_not_a_method() {
        let cases = [
            (
                CompanionLanguage::Swift,
                "tac.swift",
                "final class CompanionService {\n  let runtime = \"Swift\"\n}\n",
                "\"runtime\": .field({ tacInstance.runtime }),",
            ),
            (
                CompanionLanguage::Kotlin,
                "tac.kt",
                "class CompanionService {\n  val runtime = \"Kotlin\"\n}\n",
                "\"runtime\" to TacField({ tacInstance.runtime }),",
            ),
        ];
        for (language, file_name, source, expected) in cases {
            let generated = page_table(language, file_name, source);
            assert!(generated.contains(expected), "{file_name}:\n{generated}");
            assert!(
                !generated.contains("runtime()"),
                "{file_name}:\n{generated}"
            );
        }
    }

    #[test]
    fn a_platform_width_integer_field_crosses_as_a_number() {
        let table =
            rust_member_table(Sources::PLATFORM_WIDTH_FIELD, "client/pages/tac.rs").expect("table");
        assert!(table.contains("as i64"), "{table}");
        assert!(!table.contains("i64::from"), "{table}");
    }

    #[test]
    fn a_private_member_is_not_in_the_table() {
        let cases = [
            (
                CompanionLanguage::Swift,
                "tac.swift",
                Sources::SWIFT_PRIVATE_MEMBER,
            ),
            (
                CompanionLanguage::Kotlin,
                "tac.kt",
                Sources::KOTLIN_PRIVATE_MEMBER,
            ),
            (
                CompanionLanguage::CSharp,
                "tac.cs",
                Sources::CSHARP_PRIVATE_MEMBER,
            ),
        ];
        for (language, file_name, source) in cases {
            let generated = page_table(language, file_name, source);
            assert!(generated.contains("untime"), "{file_name}:\n{generated}");
            assert!(!generated.contains("ecret"), "{file_name}:\n{generated}");
        }
    }

    #[test]
    fn a_swift_class_becomes_a_member_table() {
        let generated = member_table(
            CompanionLanguage::Swift,
            Sources::SWIFT_CLASS,
            "client/services/CompanionService.swift",
        )
        .expect("a table");
        for expected in [
            "let tacInstance = CompanionService()",
            "tacField(Int.self, $0) ?? tacInstance.count",
            "\"label\": .field({ tacInstance.label }),",
            ".method({ _ in try tacInstance.doubled() })",
        ] {
            assert!(generated.contains(expected), "{generated}");
        }
        for hidden in ["\"behaviors\"", "\"clock\""] {
            assert!(!generated.contains(hidden), "{generated}");
        }
    }

    #[test]
    fn a_swift_async_method_is_a_task_that_answers_json() {
        let source = "final class NotesService {\n  \
                      func find(_ key: BehaviorJSON, limit: Int) async throws -> BehaviorJSON { key }\n  \
                      func save(_ id: String) async throws {}\n}\n";
        let generated = member_table(
            CompanionLanguage::Swift,
            source,
            "client/services/NotesService.swift",
        )
        .expect("a table");
        assert!(
            generated.contains(
                "\"find\": .task({ tacArguments in tacParseJSON(try await tacInstance.find(\
                 BehaviorJSON.parse(tacArgumentText(tacArguments, 0)), limit: tacArgument(tacArguments, 1)).encoded()) }),"
            ),
            "{generated}"
        );
        assert!(
            generated.contains(
                "\"save\": .task({ tacArguments in try await tacInstance.save(tacArgument(tacArguments, 0)) }),"
            ),
            "{generated}"
        );
    }

    #[test]
    fn a_swift_method_passes_its_arguments_with_their_labels() {
        let source = "final class CounterService {\n  var count: Int = 0\n\n  \
                      func add(_ by: Int, why: String, with note: String = \"\") -> String { why }\n}\n";
        let generated = member_table(
            CompanionLanguage::Swift,
            source,
            "client/services/CounterService.swift",
        )
        .expect("a table");
        assert!(
            generated.contains(
                "\"add\": .method({ tacArguments in try tacInstance.add(tacArgument(tacArguments, 0), \
                 why: tacArgument(tacArguments, 1), with: tacArgument(tacArguments, 2)) }),"
            ),
            "{generated}"
        );
    }

    #[test]
    fn rust_methods_take_json_arguments_and_keep_the_rest_inside() {
        let generated =
            rust_member_table(Sources::RUST_ARGUMENTS, "client/services/DrawerService.rs")
                .expect("a table");
        assert!(generated.contains(Sources::RUST_BINDINGS), "{generated}");
        assert!(
            generated.contains("it.borrow_mut().dismiss(&a0, a1)"),
            "{generated}"
        );
        assert!(
            generated.contains("it.borrow_mut().keep(a0)"),
            "{generated}"
        );
        assert!(!generated.contains("\"hidden\""), "{generated}");
        assert!(!generated.contains("privateNote"), "{generated}");
    }

    #[test]
    fn rust_fallible_methods_become_tasks_and_only_async_ones_wait() {
        let generated =
            rust_member_table(Sources::RUST_FALLIBLE, "client/services/NotesService.rs")
                .expect("a table");
        for expected in [
            "(\"remember\", TacMember::Task(",
            "match service.remember(a0) {",
            "match service.recall().await {",
        ] {
            assert!(generated.contains(expected), "{expected}: {generated}");
        }
    }

    #[test]
    fn csharp_behavior_methods_run_as_tasks_and_pass_json() {
        let generated = member_table(
            CompanionLanguage::CSharp,
            Sources::CSHARP_BEHAVIOR_SERVICE,
            "client/services/NotesService.cs",
        )
        .expect("a table");
        for expected in [
            "[\"find\"] = TacMember.TaskMethod(async arguments => { return Tac.PlainJson(await Instance.find(BehaviorJSON.Parse(Tac.EncodeValue((arguments.Length > 0 ? arguments[0] : null))))); })",
            "[\"forget\"] = TacMember.TaskMethod(async arguments => { await Instance.forget(BehaviorJSON.Parse(Tac.EncodeValue((arguments.Length > 0 ? arguments[0] : null)))); return null; })",
            "[\"label\"] = TacMember.Method(arguments => Tac.PlainJson(Instance.label()))",
            "[\"reads\"] = TacMember.Field(",
        ] {
            assert!(generated.contains(expected), "{generated}");
        }
        assert!(!generated.contains("\"system\""), "{generated}");
        assert!(!generated.contains("\"behaviors\""), "{generated}");
    }

    #[test]
    fn rust_behavior_values_stay_inside_while_models_still_bind() {
        let generated = rust_member_table(
            Sources::RUST_BEHAVIOR_AND_MODEL_SERVICE,
            "client/services/NotesService.rs",
        )
        .expect("a table");
        for hidden in [
            "\"find\"",
            "\"last\"",
            "\"behaviors\"",
            "BehaviorValue as TacModel",
        ] {
            assert!(!generated.contains(hidden), "{hidden}: {generated}");
        }
        for expected in [
            "\"look\"",
            "TacModel::write(it.borrow().product.clone())",
            "<Product as TacModel>::read(&value)",
        ] {
            assert!(generated.contains(expected), "{expected}: {generated}");
        }
    }

    #[test]
    fn csharp_behavior_runtime_types_stay_inside_while_models_still_bind() {
        let generated = member_table(
            CompanionLanguage::CSharp,
            Sources::CSHARP_BEHAVIOR_AND_MODEL_SERVICE,
            "client/services/NotesService.cs",
        )
        .expect("a table");
        for hidden in [
            "Instance.signal",
            "Instance.Keep(",
            "TacModels.Read<BehaviorSignal>",
        ] {
            assert!(!generated.contains(hidden), "{hidden}: {generated}");
        }
        for expected in [
            "TacModels.Plain(Instance.Product)",
            "Instance.Choose(TacModels.Read<Product>(",
        ] {
            assert!(generated.contains(expected), "{expected}: {generated}");
        }
    }

    #[test]
    fn csharp_methods_take_json_arguments_and_object_fields_pass_through() {
        let generated = member_table(
            CompanionLanguage::CSharp,
            Sources::CSHARP_ARGUMENTS,
            "client/services/DrawerService.cs",
        )
        .expect("a table");
        assert!(
            generated.contains("value => Instance.Entries = value"),
            "{generated}"
        );
        assert!(
            generated.contains(Sources::CSHARP_DISMISS_CALL),
            "{generated}"
        );
        assert!(!generated.contains("\"hidden\""), "{generated}");
    }

    #[test]
    fn a_rust_struct_and_its_inherent_impl_become_a_table() {
        let generated = rust_member_table(
            Sources::RUST_STRUCT_WITH_DEFAULT,
            "client/services/CompanionService.rs",
        )
        .expect("a table");
        assert!(!generated.contains("\"default\""), "{generated}");
        for expected in [
            "\"doubled\", TacMember::Method",
            "TacValue::Int((it.borrow().count.clone()) as i64)",
            "TacValue::Text((it.borrow().label.clone()).to_string())",
            "value.as_text()",
            "value.as_int() as i32",
        ] {
            assert!(generated.contains(expected), "{generated}");
        }
    }

    #[test]
    fn a_borrowed_string_field_is_read_only_rather_than_dropped() {
        let table =
            rust_member_table(Sources::RUST_BORROWED_STRING, "client/pages/tac.rs").expect("table");
        assert!(table.contains("\"runtime\""), "{table}");
        assert!(table.contains("TacValue::Text"), "{table}");
        assert!(table.contains("write: None"), "{table}");
        assert!(!table.contains("runtime.clone()"), "{table}");
    }

    #[test]
    fn a_rust_service_hides_the_http_client_it_holds() {
        let table = rust_member_table(
            Sources::RUST_HTTP_CLIENT_SERVICE,
            "client/services/CatalogService.rs",
        )
        .expect("table");
        assert!(table.contains("\"count\""), "{table}");
        assert!(table.contains("\"load\""), "{table}");
        for hidden in [
            "\"catalog\"",
            "\"all\"",
            "as CatalogClient",
            "catalog.clone()",
        ] {
            assert!(!table.contains(hidden), "{hidden}:\n{table}");
        }
    }

    #[test]
    fn a_csharp_member_without_an_access_modifier_is_private() {
        let table = member_table(
            CompanionLanguage::CSharp,
            Sources::CSHARP_HTTP_CLIENT_SERVICE,
            "client/services/CatalogService.cs",
        )
        .expect("table");
        assert!(table.contains("[\"count\"]"), "{table}");
        assert!(table.contains("[\"load\"]"), "{table}");
        assert!(!table.contains("_catalog"), "{table}");
        assert!(!table.contains("Delegate"), "{table}");
    }

    #[test]
    fn a_needs_all_service_is_built_without_a_constructor() {
        let rust = owner_table(
            CompanionLanguage::Rust,
            "struct TocService {\n    page_path: String,\n    entries: TacValue,\n}\n",
            "client/services/TocService.rs",
            &[],
            "",
            true,
        )
        .expect("NeedsAll struct table");
        assert!(
            rust.contains("TocService { page_path: ::core::default::Default::default(), entries: ::core::default::Default::default() }"),
            "{rust}"
        );
        let csharp = owner_table(
            CompanionLanguage::CSharp,
            "public class DocumentationService\n{\n    public string Source = \"page.json\";\n    public required object Docs;\n    public required object Features;\n}\n",
            "client/services/DocumentationService.cs",
            &[],
            "",
            true,
        )
        .expect("required members table");
        assert!(
            csharp.contains("new DocumentationService() { Docs = default!, Features = default! }"),
            "{csharp}"
        );
        assert!(csharp.contains("value => Instance.Docs ="), "{csharp}");
    }

    #[test]
    fn a_rust_struct_without_a_constructor_is_a_diagnostic() {
        let failure = rust_member_table(
            "pub struct CompanionService {\n    count: i32,\n}\n",
            "client/services/CompanionService.rs",
        )
        .expect_err("no constructor");
        let message = failure.to_string();
        assert!(message.contains("needs a constructor"), "{failure}");
        assert!(message.contains("fn new() -> Self"), "{failure}");
    }

    #[test]
    fn a_rust_constructor_is_used_over_default() {
        let table =
            rust_member_table(Sources::RUST_CONSTRUCTOR, "client/pages/tac.rs").expect("table");
        assert!(
            table.contains("RefCell::new(CompanionService::new())"),
            "{table}"
        );
        assert!(!table.contains("\"new\""), "{table}");
    }

    #[test]
    fn a_hand_written_table_is_rejected_without_owner_lifecycle() {
        let source = "class CompanionService { var count: Int = 1 }\n\
                      let tac: [String: TacMember] = [:]\n";
        assert!(member_table(CompanionLanguage::Swift, source, "x/tac.swift").is_err());
    }

    #[test]
    fn a_service_file_owns_the_type_it_names() {
        let swift = "final class CatalogProperties {}\n\n\
                     final class SettingsService { var title: String = \"Catalog\" }\n";
        let table = member_table(
            CompanionLanguage::Swift,
            swift,
            "client/services/SettingsService.swift",
        )
        .expect("named service");
        assert!(table.contains("SettingsService()"), "{table}");
        assert!(!table.contains("CatalogProperties()"), "{table}");
        assert!(table.contains("\"title\""), "{table}");

        let rust = "#[derive(Default)]\nstruct CatalogProperties {}\n\
                    #[derive(Default)]\nstruct SettingsService { title: i64 }\n";
        let table = rust_member_table(rust, "client/services/SettingsService.rs").expect("named");
        assert!(
            table.contains("<SettingsService as ::core::default::Default>::default()"),
            "{table}"
        );
        assert!(table.contains("\"title\""), "{table}");

        let table = member_table(
            CompanionLanguage::Swift,
            "final class CompanionService { var count: Int = 1 }\n",
            "client/pages/tac.swift",
        )
        .expect("unnamed");
        assert!(table.contains("CompanionService()"), "{table}");
    }

    #[test]
    fn rust_snake_case_native_members_select_the_matching_declared_service() {
        let source = "use crate::utils::TitleUtils as Titles;\n\
                      #[derive(Default)]\nstruct EarlierService {}\n\
                      #[derive(Default)]\nstruct LabelService;\n\
                      impl LabelService {\n    pub fn read(&self) -> String { Titles::text() }\n}\n";
        for path in [
            "client/services/feature/native/label_service.rs",
            "client/services/feature/native/LabelService.rs",
        ] {
            assert_eq!(
                owner_name(CompanionLanguage::Rust, source, path).as_deref(),
                Some("LabelService")
            );
            assert!(RustGraph::supports_arc(source, path, true).expect("immutable owner"));
            let table = RustGraph::table(source, path, "scope.label()", (&[], ""))
                .expect("named native graph owner");
            assert!(table.contains("fn tac_members_LabelService("), "{table}");
            assert!(table.contains("\"read\""), "{table}");
            assert!(!table.contains("tac_members_EarlierService"), "{table}");
        }
    }

    #[test]
    fn rust_snake_case_native_members_preserve_declared_type_mismatch_errors() {
        let failure = rust_member_table(
            "#[derive(Default)]\nstruct OtherService { count: i64 }\n",
            "client/services/feature/native/label_service.rs",
        )
        .expect_err("the filename must identify its actual service");
        assert!(
            failure
                .to_string()
                .contains("declares no struct named 'label_service'"),
            "{failure}"
        );
    }

    #[test]
    fn a_service_file_without_its_named_type_is_refused() {
        let failure = member_table(
            CompanionLanguage::Swift,
            "final class Delegate { var count: Int = 1 }\n",
            "client/services/PanelService.swift",
        )
        .expect_err("absent");
        let message = failure.to_string();
        assert!(
            message.contains("declares no class named 'PanelService'"),
            "{message}"
        );
        assert!(message.contains("ADR 0030"), "{message}");
    }

    #[test]
    fn a_service_exposing_no_members_is_refused_in_every_language() {
        let empty_services = [
            (CompanionLanguage::Swift, "final class PanelService {\n}\n"),
            (CompanionLanguage::Kotlin, "class PanelService {\n}\n"),
            (
                CompanionLanguage::CSharp,
                "public class PanelService {\n}\n",
            ),
        ];
        for (language, source) in empty_services {
            let failure = member_table(language, source, "client/services/PanelService.swift")
                .expect_err("empty");
            assert!(
                failure.to_string().contains("exposes no members"),
                "{failure}"
            );
        }
        let failure = rust_member_table(
            "#[derive(Default)]\nstruct PanelService {}\n",
            "client/services/PanelService.rs",
        )
        .expect_err("empty");
        assert!(
            failure.to_string().contains("exposes no members"),
            "{failure}"
        );
    }

    #[test]
    fn a_lifecycle_only_service_still_stages() {
        let table = owner_table(
            CompanionLanguage::Swift,
            "final class PanelService {\n    func start() {}\n}\n",
            "client/services/PanelService.swift",
            &[String::from("start")],
            "\"start\": .hook(false, { tacInstance.start() }),\n",
            false,
        )
        .expect("hook entry keeps the table populated");
        assert!(table.contains("\"start\": .hook"), "{table}");
        assert!(!table.contains("[:]"), "{table}");
    }

    #[test]
    fn a_mutable_field_without_a_type_is_a_diagnostic() {
        let failure = member_table(
            CompanionLanguage::Swift,
            "class CompanionService {\n    var count = 6\n}\n",
            "client/services/CompanionService.swift",
        )
        .expect_err("untyped");
        assert!(
            failure.to_string().contains("needs a declared type"),
            "{failure}"
        );
    }

    #[test]
    fn a_method_body_does_not_contribute_members() {
        let generated = member_table(
            CompanionLanguage::Kotlin,
            Sources::KOTLIN_METHOD_BODY,
            "x/tac.kt",
        )
        .expect("a table");
        assert!(!generated.contains("scratch"), "{generated}");
        assert!(
            generated.contains("\"doubled\" to TacMethod"),
            "{generated}"
        );
        assert!(generated.contains("tacInt(it)"), "{generated}");
    }

    #[test]
    fn a_csharp_class_reads_types_first() {
        let csharp = member_table(
            CompanionLanguage::CSharp,
            "public class Companion\n{\n    public int Count = 6;\n    \
             public int Doubled() => Count * 2;\n}\n",
            "x/tac.cs",
        )
        .expect("a table");
        assert!(csharp.contains("[\"count\"]"), "{csharp}");
        assert!(csharp.contains("Convert.ToInt32(value)"), "{csharp}");
    }

    #[test]
    fn a_csharp_decimal_field_is_written_as_a_decimal() {
        let csharp = member_table(
            CompanionLanguage::CSharp,
            "public class Companion\n{\n    public decimal Price = 6m;\n}\n",
            "x/tac.cs",
        )
        .expect("a table");
        assert!(
            csharp.contains("Instance.Price = Convert.ToDecimal(value)"),
            "{csharp}"
        );
    }

    #[test]
    fn a_byte_order_mark_does_not_hide_the_class_behind_it() {
        let generated = member_table(
            CompanionLanguage::CSharp,
            "\u{feff}public class Companion\n{\n    public int Count { get; set; } = 6;\n}\n",
            "x/tac.cs",
        )
        .expect("a table");
        assert!(generated.contains("TacBridge"), "{generated}");
        assert!(generated.contains("[\"count\"]"), "{generated}");
    }

    #[test]
    fn a_field_the_author_cannot_assign_gets_no_setter() {
        let csharp = member_table(
            CompanionLanguage::CSharp,
            Sources::CSHARP_READ_ONLY_FIELDS,
            "x/tac.cs",
        )
        .expect("a table");
        assert!(
            csharp.contains("Field(() => Instance.Count, value =>"),
            "{csharp}"
        );
        for read_only in ["Instance.Label)", "Instance.Fixed)", "Instance.Reading)"] {
            assert!(csharp.contains(read_only), "{read_only} in {csharp}");
        }
        assert!(!csharp.contains("Instance.Label ="), "{csharp}");
    }
}
