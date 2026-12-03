#![allow(clippy::expect_used)]

use super::fsharp_tests::{run_driver, write};
use super::{BuildJobs, WebLanguage, build_all};
use std::path::Path;
use yckr_core::node_driver::NodeDriver;

struct CppStopPage;

impl CppStopPage {
    const SERVICE: &'static str = "#pragma once\n#include <cstdio>\n#include <string>\n\n\
         class [[Service]] WelcomeService {\npublic:\n    int count = 0;\n\n    \
         [[OnStart]] void start() { std::puts(\"hook: start welcome\"); }\n\n    \
         [[OnStop]] void stop() { std::printf(\"hook: stop welcome at %d\\n\", count); }\n\n    \
         int bump() { count += 1; return count; }\n};\n";

    const DRIVER: &'static str = "import { readFile } from 'node:fs/promises'\n\
         globalThis.fetch = async (url) => new Response(await readFile(url))\n\
         const lines = []\n\
         for (const level of ['log', 'info', 'warn', 'error']) console[level] = (...values) => lines.push(values.join(' '))\n\
         const { default: WelcomeService, __tachyon_event_plan__: plan } = await import('./WelcomeService.js')\n\
         const { default: ApplicationEvents } = await import('./application-events.mjs')\n\
         const bus = new ApplicationEvents({ changed: () => {}, failed: () => { throw new Error('Event delivery failed') } })\n\
         const welcome = new WelcomeService({})\n\
         bus.attach(welcome, plan.types[0], { applicationEventPublisher: null })\n\
         await bus.initialize(welcome)\n\
         const bumped = [welcome.bump(), welcome.bump()]\n\
         const running = lines.filter((line) => line.startsWith('hook: '))\n\
         bus.dispose(welcome)\n\
         await new Promise((resolve) => setTimeout(resolve, 50))\n\
         process.stdout.write(`${JSON.stringify({ bumped, running, lines: lines.filter((line) => line.startsWith('hook: ')) })}\\n`)\n\
         process.exit(0)\n";

    fn ready() -> bool {
        let compiler = yckr_core::program_probe::ProgramProbe::answers("em++", "--version");
        crate::required_toolchain::RequiredToolchain::checked(
            "em++ and node",
            [compiler, NodeDriver::available()] == [true, true],
        )
    }

    async fn publish(root: &Path) {
        let path = write(root, "client/services/WelcomeService.hpp", Self::SERVICE);
        let services = [(
            String::from("welcome"),
            String::from("WelcomeService"),
            WebLanguage::Cpp,
            path,
        )];
        let profile = crate::BuildProfile::Development;
        let built = build_all(root, &services, &BuildJobs::new(1), profile)
            .await
            .unwrap_or_else(|failure| panic!("{failure}"));
        for (name, bytes) in built.files {
            write(root, &name, "");
            std::fs::write(root.join(name), bytes).expect("publish");
        }
        write(
            root,
            "application-events.mjs",
            concat!(
                include_str!("../template/application-events.js"),
                "\nexport default TacApplicationEvents\n"
            ),
        );
    }
}

#[tokio::test]
async fn a_cpp_service_runs_its_stop_hook_when_its_owner_is_disposed() {
    if !CppStopPage::ready() {
        eprintln!("skipping: em++ (Emscripten) or node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    CppStopPage::publish(root.path()).await;
    let report = run_driver(root.path(), CppStopPage::DRIVER);
    assert_eq!(report["bumped"], serde_json::json!([1, 2]), "{report}");
    assert_eq!(
        report["running"],
        serde_json::json!(["hook: start welcome"]),
        "{report}"
    );
    assert_eq!(
        report["lines"],
        serde_json::json!(["hook: start welcome", "hook: stop welcome at 2"]),
        "{report}"
    );
}

const CPP_NEEDED_FILES: [(&str, &str); 2] = [
    (
        "client/services/NotesService.hpp",
        "#pragma once\n#include <string>\n\nclass [[Service]] NotesService {\npublic:\n    \
         [[LocalState]] int visits = 0;\n    [[SessionState]] std::string draft;\n\n    \
         void keep(std::string text) {\n        visits += 1;\n        draft = text;\n    }\n};\n",
    ),
    (
        "client/services/EditorService.hpp",
        "#pragma once\n#include <string>\n#include \"NotesService.hpp\"\n\nclass [[Service]] EditorService {\npublic:\n    \
         [[Needs]] NotesService& notes;\n\n    \
         void write(std::string text) { notes.keep(text); }\n    \
         std::string draft() { return notes.draft; }\n    \
         int visits() { return notes.visits; }\n};\n",
    ),
];

#[tokio::test]
async fn a_cpp_service_that_another_cpp_service_needs_keeps_its_saved_fields() {
    if !CppStopPage::ready() {
        eprintln!("skipping: em++ or node is unavailable");
        return;
    }
    let proof = super::needed_state_proof::NeededStateProof {
        language: WebLanguage::Cpp,
        files: &CPP_NEEDED_FILES,
        prefix: super::needed_state_proof::NeededStateProof::FETCH,
        setup: |_| {},
    };
    let report = proof.run().await;
    super::needed_state_proof::NeededStateProof::assert_saved(&report);
}
