use crate::application_settings::ApplicationSettings;
use crate::backend_doctor::BackendDoctor;
use crate::backend_support::TestResult;
use crate::fake_programs::FakePrograms;
use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use std::error::Error;
use std::os::unix::fs::symlink;
use std::process::Command;

struct DoctorPaths;

impl DoctorPaths {
    const PATH: &'static str = "PATH";
    const ANSWERING: &'static str = "#!/bin/sh\nexit 0\n";
    const NODE: &'static str = "node";
    const BUN: &'static str = "bun";
    const NODE_AND_BUN: [&'static str; 2] = [Self::BUN, Self::NODE];
    const ONLY_BUN: [&'static str; 1] = [Self::BUN];
    const ONLY_NODE: [&'static str; 1] = [Self::NODE];
    const EXPECTED: [&'static str; 7] = [
        "node", "java", "dotnet", "kotlinc", "groovyc", "php-cgi", "cargo",
    ];
    const ONCE: [&'static str; 3] = ["php-cgi", "node", "java"];
    const DISCOVERY_FILES: [(&'static str, &'static str); 14] = [
        ("server/controllers/AController.js", "source"),
        ("server/controllers/BController.py", "source"),
        ("server/controllers/typescript/CController.ts", "source"),
        ("server/controllers/DController.java", "source"),
        ("server/controllers/EController.cs", "source"),
        ("server/controllers/FController.kt", "source"),
        ("server/controllers/HController.groovy", "source"),
        ("server/services/GService.swift", "source"),
        ("middleware.php", "source"),
        ("server/workers/cleanup.rs", "source"),
        ("fixtures/decoy/yon.ts", "source"),
        ("docs/examples/yon.py", "source"),
        ("generated/preludes/prelude.php", "source"),
        (
            ".tachyonrc",
            r#"{"workers":{"server/workers/cleanup.rs":{"every_seconds":60}}}"#,
        ),
    ];
    const JAVASCRIPT_FILES: [(&'static str, &'static str); 1] =
        [("server/controllers/AController.js", "source")];
    const LIVE_FILES: [(&'static str, &'static str); 1] =
        [("server/controllers/LiveController.js", "source")];
    const OUTSIDE_FILES: [(&'static str, &'static str); 1] = [("nested/yon.py", "source")];
    const CONTROLLERS: &'static str = "server/controllers";
    const OUTSIDE_LINK: &'static str = "outside";
    const LIVE_FOLDER: &'static str = "live";
    const CYCLE_LINK: &'static str = "live/parent";
    const CONFIGURED_RUN: &'static str = "/opt/javascript/run";
    const RUNTIME_CASES: [(&'static [&'static str], Option<&'static str>, &'static str); 6] = [
        (&Self::ONLY_NODE, None, Self::NODE),
        (&Self::ONLY_BUN, None, Self::BUN),
        (&Self::NODE_AND_BUN, None, Self::NODE),
        (&[], None, Self::NODE),
        (&Self::ONLY_NODE, Some(Self::BUN), Self::BUN),
        (
            &Self::NODE_AND_BUN,
            Some(Self::CONFIGURED_RUN),
            BackendDoctor::JAVASCRIPT_RUNTIME,
        ),
    ];

    fn installed(names: &[&str]) -> Result<FakePrograms, Box<dyn Error>> {
        let programs = FakePrograms::new()?;
        for name in names {
            programs.write(name, Self::ANSWERING)?;
        }
        Ok(programs)
    }

    fn with_only(command: &mut Command, programs: &FakePrograms) {
        command.env(Self::PATH, programs.folder());
    }

    fn configure(project: &HandlerProject, configured: Option<&str>) -> TestResult {
        if let Some(configured) = configured {
            ApplicationSettings::set_runtime(
                project.root(),
                ApplicationSettings::JAVASCRIPT,
                configured,
            )?;
        }
        Ok(())
    }

    fn commands_with(
        project: &HandlerProject,
        installed: &[&str],
        configured: Option<&str>,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let programs = Self::installed(installed)?;
        Self::configure(project, configured)?;
        let mut command = BackendDoctor::command(project);
        Self::with_only(&mut command, &programs);
        Ok(BackendDoctor::commands(&BackendDoctor::report(
            &mut command,
        )?))
    }

    fn runtime_is_chosen(case: (&[&str], Option<&str>, &str)) -> TestResult {
        let (installed, configured, expected) = case;
        let project = BackendDoctor::project(&Self::JAVASCRIPT_FILES)?;
        let commands = Self::commands_with(&project, installed, configured)?;
        assert_eq!(commands, [expected], "{installed:?} {configured:?}");
        Ok(())
    }
}

#[test]
fn backend_discovery_is_limited_to_maintained_source_roots_and_configured_workers() -> TestResult {
    let project = BackendDoctor::project(&DoctorPaths::DISCOVERY_FILES)?;
    let commands = DoctorPaths::commands_with(&project, &DoctorPaths::ONLY_NODE, None)?;
    for expected in DoctorPaths::EXPECTED {
        assert!(
            BackendDoctor::includes(&commands, expected),
            "{expected}: {commands:?}"
        );
    }
    assert!(
        BackendDoctor::includes(&commands, HandlerToolchain::PYTHON),
        "{commands:?}"
    );
    for once in DoctorPaths::ONCE {
        let count = BackendDoctor::count_of(&commands, once);
        assert_eq!(count, 1, "{once}: {commands:?}");
    }
    Ok(())
}

fn picks_the_runtime(case: (&'static [&'static str], Option<&'static str>, &'static str)) {
    DoctorPaths::runtime_is_chosen(case).unwrap_or_else(|error| panic!("{case:?}: {error}"));
}

one_test_per_case!(
    yon_javascript_runtime_is_the_installed_program_or_the_configured_one,
    picks_the_runtime,
    all DoctorPaths::RUNTIME_CASES,
    [
        node_alone => DoctorPaths::RUNTIME_CASES[0],
        bun_alone => DoctorPaths::RUNTIME_CASES[1],
        node_before_bun => DoctorPaths::RUNTIME_CASES[2],
        nothing_installed => DoctorPaths::RUNTIME_CASES[3],
        configured_bun => DoctorPaths::RUNTIME_CASES[4],
        configured_path => DoctorPaths::RUNTIME_CASES[5],
    ]
);

#[test]
fn backend_discovery_never_follows_outside_or_cyclic_directory_symlinks() -> TestResult {
    let project = BackendDoctor::project(&DoctorPaths::LIVE_FILES)?;
    let outside = BackendDoctor::project(&DoctorPaths::OUTSIDE_FILES)?;
    let controllers = project.root().join(DoctorPaths::CONTROLLERS);
    symlink(outside.root(), controllers.join(DoctorPaths::OUTSIDE_LINK))?;
    std::fs::create_dir_all(controllers.join(DoctorPaths::LIVE_FOLDER))?;
    symlink(&controllers, controllers.join(DoctorPaths::CYCLE_LINK))?;
    let commands = DoctorPaths::commands_with(&project, &DoctorPaths::ONLY_NODE, None)?;
    assert!(
        BackendDoctor::includes(&commands, DoctorPaths::NODE),
        "{commands:?}"
    );
    assert!(
        !BackendDoctor::includes(&commands, HandlerToolchain::PYTHON),
        "{commands:?}"
    );
    Ok(())
}
