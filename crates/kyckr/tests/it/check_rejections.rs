#![allow(clippy::expect_used)]

use crate::support::json_http::JsonHttp;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use std::path::{Path, PathBuf};

struct CheckLanguage {
    extension: &'static str,
    programs: &'static [&'static str],
}

impl CheckLanguage {
    const ALL: [Self; 15] = [
        Self {
            extension: "java",
            programs: &["java", "javac"],
        },
        Self {
            extension: "groovy",
            programs: &["java", "groovyc"],
        },
        Self {
            extension: "hpp",
            programs: &["clang++"],
        },
        Self {
            extension: "cs",
            programs: &["dotnet"],
        },
        Self {
            extension: "fs",
            programs: &["dotnet"],
        },
        Self {
            extension: "js",
            programs: &["node"],
        },
        Self {
            extension: "ts",
            programs: &["node"],
        },
        Self {
            extension: "kt",
            programs: &["java", "kotlinc"],
        },
        Self {
            extension: "dart",
            programs: &["dart"],
        },
        Self {
            extension: "php",
            programs: &["php-cgi"],
        },
        Self {
            extension: "rb",
            programs: &["ruby"],
        },
        Self {
            extension: "py",
            programs: &["python3"],
        },
        Self {
            extension: "go",
            programs: &["go"],
        },
        Self {
            extension: "rs",
            programs: &["cargo", "rustc"],
        },
        Self {
            extension: "lua",
            programs: &["lua"],
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no check language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let checked: Vec<bool> = self
            .programs
            .iter()
            .map(|program| Toolchain::checked(program, Self::runs(program)))
            .collect();
        checked.into_iter().all(|found| found)
    }

    fn runs(program: &str) -> bool {
        let flag = match program {
            "java" | "javac" | "kotlinc" => "-version",
            "lua" => "-v",
            "go" => "version",
            _ => "--version",
        };
        ProgramProbe::answers(program, flag)
    }

    fn write_project(&self, root: &Path) {
        for role in ["models", "services", "controllers"] {
            let source = CheckRejections::examples().join(role);
            let target = root.join("server").join(role);
            std::fs::create_dir_all(&target).expect("role folder");
            for entry in std::fs::read_dir(&source).expect("examples") {
                let path = entry.expect("example").path();
                let matches = path
                    .extension()
                    .is_some_and(|found| found == self.extension);
                if matches {
                    let name = path.file_name().expect("file name");
                    std::fs::copy(&path, target.join(name)).expect("copy example");
                }
            }
        }
    }

    async fn answers(&self) -> Vec<String> {
        let root = tempfile::tempdir().expect("project");
        self.write_project(root.path());
        let rejected = CheckRejections::rejected();
        let mut bodies = vec![CheckRejections::ACCEPTED];
        for (body, _) in &rejected {
            bodies.push(body.as_str());
        }
        JsonHttp::post_all(root.path(), "/orders", &bodies).await
    }
}

struct CheckRejections;

impl CheckRejections {
    const ACCEPTED: &'static str = r#"{"name":"order","level":3}"#;

    fn examples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../website/content/docs/annotations/validation-yon/server")
    }

    fn rejected() -> Vec<(String, String)> {
        let long_name = "a".repeat(81);
        vec![
            (
                String::from(r#"{"name":"order","level":null}"#),
                Self::errors(&[("level", "Required")]),
            ),
            (
                String::from(r#"{"name":"","level":0}"#),
                Self::errors(&[("level", "Min"), ("name", "NotEmpty"), ("name", "Length")]),
            ),
            (
                String::from(r#"{"name":"   ","level":0}"#),
                Self::errors(&[("level", "Min"), ("name", "NotEmpty")]),
            ),
            (
                format!(r#"{{"name":"{long_name}","level":10}}"#),
                Self::errors(&[("level", "Max"), ("name", "Length")]),
            ),
        ]
    }

    fn errors(pairs: &[(&str, &str)]) -> String {
        let entries: Vec<String> = pairs
            .iter()
            .map(|(field, rule)| format!(r#"{{"field":"{field}","rule":"{rule}"}}"#))
            .collect();
        format!(
            r#"{{"type":"about:blank","title":"Invalid input","status":422,"errors":[{}],"truncated":false}}"#,
            entries.join(",")
        )
    }

    fn body(extension: &str, response: &str) -> String {
        let (head, body) = response
            .split_once("\r\n\r\n")
            .unwrap_or_else(|| panic!("{extension}: {response}"));
        let status_line = head.lines().next().unwrap_or_default();
        let content_type = head.contains("content-type: application/problem+json");
        assert!(
            status_line == "HTTP/1.1 422 Unprocessable Entity" && content_type,
            "{extension}: {response}"
        );
        body.to_owned()
    }

    fn without_reference(extension: &str, body: &str) -> String {
        let answered: serde_json::Value =
            serde_json::from_str(body).unwrap_or_else(|_| panic!("{extension}: {body}"));
        let reference = answered["reference"].as_str().unwrap_or_default();
        assert!(!reference.is_empty(), "{extension}: {body}");
        body.replace(&format!(r#","reference":"{reference}""#), "")
    }

    fn check(extension: &str, answers: &[String]) -> Vec<String> {
        let (accepted, rejected) = answers.split_first().expect("answers");
        assert!(
            accepted.starts_with("HTTP/1.1 200 OK"),
            "{extension}: {accepted}"
        );
        rejected
            .iter()
            .map(|response| Self::without_reference(extension, &Self::body(extension, response)))
            .collect()
    }
}

async fn answers_the_same_problem_in(extension: &str) {
    let expected: Vec<String> = CheckRejections::rejected()
        .into_iter()
        .map(|(_, errors)| errors)
        .collect();
    let language = CheckLanguage::named(extension);
    if !language.available() {
        return;
    }
    let answers = language.answers().await;
    let bodies = CheckRejections::check(language.extension, &answers);
    assert_eq!(bodies, expected, "{}", language.extension);
}

one_test_per_case!(
    every_language_answers_the_same_problem_for_the_same_invalid_input,
    async answers_the_same_problem_in,
    all CheckLanguage::ALL.map(|language| language.extension),
    [
        java => "java",
        groovy => "groovy",
        cpp => "hpp",
        csharp => "cs",
        fsharp => "fs",
        javascript => "js",
        typescript => "ts",
        kotlin => "kt",
        dart => "dart",
        php => "php",
        ruby => "rb",
        python => "py",
        go => "go",
        rust => "rs",
        lua => "lua",
    ]
);
