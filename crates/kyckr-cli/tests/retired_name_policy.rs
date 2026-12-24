#[path = "retired_name_policy/first_files.rs"]
mod first_files;
#[path = "retired_name_policy/guide_names.rs"]
mod guide_names;
#[path = "retired_name_policy/guide_paths.rs"]
mod guide_paths;
#[path = "retired_name_policy/guide_text.rs"]
mod guide_text;
#[path = "retired_name_policy/printed_names.rs"]
mod printed_names;
#[path = "retired_name_policy/printed_text.rs"]
mod printed_text;
#[path = "retired_name_policy/retired_words.rs"]
mod retired_words;

use first_files::FirstFiles;
use guide_names::GuideNames;
use guide_paths::GuidePaths;
use printed_names::PrintedNames;
use printed_text::PrintedText;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct RetiredNamePolicy;

impl RetiredNamePolicy {
    const RETIRED_PARTS: [[&'static str; 2]; 4] = [
        ["tach", "yon::"],
        ["namespace tach", "yon"],
        ["_cpp/tach", "yon"],
        ["<tach", "yon/"],
    ];
    const SKIPPED_FOLDERS: [&'static str; 5] =
        ["target", "node_modules", "dist", "graphify-out", "adr"];
    const HISTORY_FILE: &'static str = "CHANGELOG.md";

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn retired_names() -> Vec<String> {
        Self::RETIRED_PARTS
            .iter()
            .map(|parts| parts.concat())
            .collect()
    }

    fn holds_retired_name(text: &str, retired: &[String]) -> bool {
        let lower_text = text.to_lowercase();
        retired
            .iter()
            .any(|name| lower_text.contains(name.as_str()))
    }

    fn is_skipped(path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        name.starts_with('.') || name == Self::HISTORY_FILE || Self::SKIPPED_FOLDERS.contains(&name)
    }

    fn files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(path) = pending.pop() {
            if path.is_dir() {
                pending.extend(Self::entries(&path)?);
            } else {
                found.push(path);
            }
        }
        found.sort();
        Ok(found)
    }

    fn entries(folder: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder)? {
            entries.push(entry?.path());
        }
        entries.retain(|path| !Self::is_skipped(path));
        Ok(entries)
    }

    fn file_holds_retired_name(path: &Path, retired: &[String]) -> bool {
        let content = fs::read(path).unwrap_or_default();
        Self::holds_retired_name(&String::from_utf8_lossy(&content), retired)
    }

    fn offending_files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let retired = Self::retired_names();
        let mut files = Self::files(root)?;
        files.retain(|path| Self::file_holds_retired_name(path, &retired));
        Ok(files)
    }

    fn guide_findings(
        find: impl Fn(&str) -> Vec<String>,
    ) -> Result<BTreeSet<String>, std::io::Error> {
        let mut findings = BTreeSet::new();
        for guide in GuideNames::guides(&Self::repository_root())? {
            let names = find(&fs::read_to_string(&guide)?);
            findings.extend(
                names
                    .iter()
                    .map(|name| format!("{}: {name}", guide.display())),
            );
        }
        Ok(findings)
    }

    fn first_file_findings() -> Result<Vec<String>, std::io::Error> {
        let root = Self::repository_root();
        let mut findings = Vec::new();
        for path in FirstFiles::of(&root, Self::files(&root)?) {
            let names = FirstFiles::retired_names(&path)?;
            findings.extend(
                names
                    .iter()
                    .map(|name| format!("{}: {name}", path.display())),
            );
        }
        Ok(findings)
    }

    fn missing_paths() -> Result<BTreeSet<String>, std::io::Error> {
        let root = Self::repository_root();
        let mut missing = BTreeSet::new();
        for guide in GuideNames::guides(&root)? {
            let paths = GuidePaths::missing(&root, &guide, &fs::read_to_string(&guide)?);
            missing.extend(
                paths
                    .iter()
                    .map(|path| format!("{}: {path}", guide.display())),
            );
        }
        Ok(missing)
    }

    fn program_sources() -> Result<Vec<PathBuf>, std::io::Error> {
        let mut sources = Self::files(&Self::repository_root().join("crates"))?;
        sources.retain(|path| PrintedNames::is_program_source(path));
        Ok(sources)
    }

    fn printed_findings(listed: &PrintedNames) -> Result<Vec<String>, std::io::Error> {
        let mut findings = Vec::new();
        for path in Self::program_sources()? {
            let messages = PrintedNames::messages_of(&path)?;
            let names = messages.iter().flat_map(|message| listed.unlisted(message));
            findings.extend(names.map(|name| format!("{}: {name}", path.display())));
        }
        Ok(findings)
    }

    fn all_messages() -> Result<Vec<String>, std::io::Error> {
        let mut messages = Vec::new();
        for path in Self::program_sources()? {
            messages.extend(PrintedNames::messages_of(&path)?);
        }
        Ok(messages)
    }

    fn all_guides() -> Result<String, std::io::Error> {
        let mut text = String::new();
        for guide in GuideNames::guides(&Self::repository_root())? {
            text.push_str(&fs::read_to_string(&guide)?);
            text.push_str("\n\n");
        }
        Ok(text)
    }
}

#[test]
fn the_retired_cpp_namespace_does_not_come_back() -> Result<(), std::io::Error> {
    let offending = RetiredNamePolicy::offending_files(&RetiredNamePolicy::repository_root())?;
    assert!(
        offending.is_empty(),
        "retired C++ namespace found in: {offending:?}"
    );
    Ok(())
}

#[test]
fn the_check_finds_the_retired_namespace_and_accepts_the_new_one() {
    let retired = RetiredNamePolicy::retired_names();
    let old_name = ["tach", "yon::json::JsonNode"].concat();
    assert!(RetiredNamePolicy::holds_retired_name(&old_name, &retired));
    assert!(!RetiredNamePolicy::holds_retired_name(
        "yckr::json::JsonNode",
        &retired
    ));
}

#[test]
fn the_text_of_the_guides_holds_no_retired_name() -> Result<(), std::io::Error> {
    let findings = RetiredNamePolicy::guide_findings(GuideNames::in_prose)?;
    assert!(findings.is_empty(), "retired names in text: {findings:#?}");
    Ok(())
}

#[test]
fn the_code_in_the_guides_holds_only_listed_retired_identifiers() -> Result<(), std::io::Error> {
    let listed = GuideNames::listed();
    let findings = RetiredNamePolicy::guide_findings(|text| listed.unlisted_in_code(text))?;
    assert!(findings.is_empty(), "identifiers not listed: {findings:#?}");
    Ok(())
}

#[test]
fn every_listed_retired_identifier_is_still_in_a_guide() -> Result<(), std::io::Error> {
    let unused = GuideNames::listed().unused(&RetiredNamePolicy::all_guides()?);
    assert!(unused.is_empty(), "remove from the list: {unused:#?}");
    Ok(())
}

#[test]
fn the_guide_check_tells_text_from_code() {
    let old_name = ["Tach", "yon"].concat();
    let old_word = ["Y", "on"].concat();
    let guide = format!(
        "{old_name} reads {old_word}-only files, a style and a type.\n\n`{old_name}\nHost` [link](x/{old_word}.md)\n\n```\n{old_word}Log\n```\n"
    );
    assert_eq!(
        GuideNames::in_prose(&guide),
        [old_name.clone(), format!("{old_word}-only")]
    );
    assert_eq!(
        GuideNames::listed().unlisted_in_code("`made.up` and `kyckr`"),
        Vec::<String>::new()
    );
    let made_up = format!("made.up.{old_word}");
    assert_eq!(
        GuideNames::listed().unlisted_in_code(&format!("`{made_up}`")),
        [made_up]
    );
}

#[test]
fn the_messages_of_the_tool_hold_no_retired_name() -> Result<(), std::io::Error> {
    let findings = RetiredNamePolicy::printed_findings(&PrintedNames::listed())?;
    assert!(
        findings.is_empty(),
        "retired names in messages: {findings:#?}"
    );
    Ok(())
}

#[test]
fn every_listed_printed_name_is_still_in_a_message() -> Result<(), std::io::Error> {
    let messages = RetiredNamePolicy::all_messages()?;
    let listed = PrintedNames::listed();
    let unused = listed.unused(&messages);
    assert!(unused.is_empty(), "remove from the list: {unused:#?}");
    Ok(())
}

#[test]
fn the_message_check_reads_every_kind_of_literal() {
    let old_word = ["Y", "on"].concat();
    let rust = format!(
        "// \"{old_word} comment\"\nlet quote = '\"'; f(\"{old_word}\", \"a \\\" {old_word} b\", r#\"say \"{old_word}\" now\"#);"
    );
    assert_eq!(
        PrintedText::messages(&rust, "rs"),
        [
            format!("a \\\" {old_word} b"),
            format!("say \"{old_word}\" now")
        ]
    );
    let script = format!("throw new Error('{old_word} failed') // it's");
    assert_eq!(
        PrintedText::messages(&script, "mjs"),
        [format!("{old_word} failed")]
    );
    assert_eq!(
        PrintedNames::listed().unlisted(&format!("{old_word} failed")),
        [old_word]
    );
}

#[test]
fn every_repository_path_in_a_guide_exists() -> Result<(), std::io::Error> {
    let missing = RetiredNamePolicy::missing_paths()?;
    assert!(missing.is_empty(), "paths that do not exist: {missing:#?}");
    Ok(())
}

#[test]
fn the_path_check_reads_code_text_and_links() {
    let root = RetiredNamePolicy::repository_root();
    let guide = root.join("docs/README.md");
    let markdown = "See `crates/kyckr-cli/Cargo.toml`, crates/kyckr-*, `docs/none.md` and \
        `<YCKR>/crates/made-up/`.\n[a](PROJECT_PLAN.md#part) [b](gone.md) [c](https://example.com/x)\n\
        ```sh\nnode scripts/gone.mjs\nlist[0](inside_code)\n```\n";
    assert_eq!(
        GuidePaths::missing(&root, &guide, markdown),
        ["docs/none.md", "scripts/gone.mjs", "gone.md"]
    );
}

#[test]
fn the_text_of_the_first_files_holds_no_retired_name() -> Result<(), std::io::Error> {
    let findings = RetiredNamePolicy::first_file_findings()?;
    assert!(findings.is_empty(), "retired names in text: {findings:#?}");
    Ok(())
}

#[test]
fn the_first_files_are_texts_and_manifests_outside_the_guides() {
    let root = Path::new("/repository");
    let files = [
        "README.md",
        "docs/adr/README.md",
        "crates/a/Cargo.toml",
        "a.rs",
    ];
    assert_eq!(
        FirstFiles::of(root, files.iter().map(|file| root.join(file)).collect()),
        [root.join("README.md"), root.join("crates/a/Cargo.toml")]
    );
    assert_eq!(
        FirstFiles::description("{\n  \"name\": \"a\",\n  \"description\": \"b\"\n}"),
        "  \"description\": \"b\""
    );
}
