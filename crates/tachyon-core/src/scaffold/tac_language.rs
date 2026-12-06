use super::{Choice, TemplateFiles};

type LanguageRow = (&'static str, &'static str, &'static str, &'static str);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TacLanguage {
    JavaScript,
    TypeScript,
    Dart,
    Rust,
    CSharp,
    FSharp,
    Go,
    Ruby,
    Lua,
    Cpp,
    Swift,
    Kotlin,
    Java,
    Python,
}

impl TacLanguage {
    const OUTPUT: &'static str = "client/";
    const CLANGD_PATH: &'static str = "client/.clangd";
    const CLANGD: &'static str =
        "CompileFlags:\n  Add: [-xc++, -std=c++20, -Wno-unknown-attributes]\n";
    const ROWS: [LanguageRow; 14] = [
        ("js,javascript", "JavaScript", "shell", ""),
        ("ts,typescript", "TypeScript", "typeScriptGreeting", ""),
        ("dart", "Dart", "dartGreeting", ""),
        ("rs,rust", "Rust", "rustGreeting", ""),
        ("cs,csharp,c#", "C#", "cSharpGreeting", ""),
        ("fs,fsharp,f#", "F#", "fSharpGreeting", ""),
        ("go", "Go", "goGreeting", ""),
        ("rb,ruby", "Ruby", "rubyGreeting", ""),
        ("lua", "Lua", "luaGreeting", ""),
        (
            "cpp",
            "C++",
            "cppGreeting",
            "C++ services compile to WebAssembly with Emscripten (em++ 6.0.10 or newer); C++ test units compile with clang++. client/.clangd turns off the unknown-attribute warning for the Tachyon markers.",
        ),
        (
            "swift",
            "Swift",
            "swiftGreeting",
            "Swift services run natively in macOS and iOS apps. On the web and the other targets, the page runs the JavaScript copy written beside the generated Swift service. Delete that copy to compile the service to WebAssembly with the Swift SDK for WebAssembly.",
        ),
        (
            "kt,kotlin",
            "Kotlin",
            "kotlinGreeting",
            "Kotlin services run natively in the Android app. On the web and the other targets, the page runs the JavaScript copy written beside the generated Kotlin service. Delete that copy to compile the service to WebAssembly with garbage collection (WasmGC).",
        ),
        (
            "java",
            "Java",
            "javaGreeting",
            "Java services reach every target as WebAssembly through TeaVM 0.15.0. Tachyon can install TeaVM into its cache, or you point TAC_TEAVM_HOME at the TeaVM jars.",
        ),
        (
            "py,python",
            "Python",
            "pythonGreeting",
            "Python services run on the web in the pinned Pyodide runtime. Copy its five core files into the folder that yckr doctor names; ty does not download them.",
        ),
    ];

    #[must_use]
    pub fn note(self) -> &'static str {
        self.row().3
    }

    pub(crate) fn slug(self) -> &'static str {
        self.names().split(',').nth(1).unwrap_or(self.flag_name())
    }

    pub(crate) fn instance(self) -> &'static str {
        self.row().2
    }

    pub(crate) fn files(self) -> Vec<(String, String)> {
        TemplateFiles::under(&format!("tac/{}", self.flag_name()), Self::OUTPUT)
    }

    pub(crate) fn editor_files(self) -> Vec<(String, String)> {
        self.clangd_files()
    }

    fn clangd_files(self) -> Vec<(String, String)> {
        if self != Self::Cpp {
            return Vec::new();
        }
        vec![(String::from(Self::CLANGD_PATH), String::from(Self::CLANGD))]
    }

    fn row(self) -> LanguageRow {
        Self::ROWS[self as usize]
    }
}

impl Choice for TacLanguage {
    const ALL: &'static [Self] = &[
        Self::JavaScript,
        Self::TypeScript,
        Self::Dart,
        Self::Rust,
        Self::CSharp,
        Self::FSharp,
        Self::Go,
        Self::Ruby,
        Self::Lua,
        Self::Cpp,
        Self::Swift,
        Self::Kotlin,
        Self::Java,
        Self::Python,
    ];
    const QUESTION: &'static str =
        "Which languages do you want for the pages (Tac)? You can choose more than one.";

    fn names(self) -> &'static str {
        self.row().0
    }

    fn label(self) -> &'static str {
        self.row().1
    }
}
