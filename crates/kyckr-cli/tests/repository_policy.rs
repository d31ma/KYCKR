use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct RepositoryPolicy;

impl RepositoryPolicy {
    const API_FOLDER: &'static str = "api";
    const README_FILE: &'static str = "README.md";
    const YCKR_CONTRACTS: &'static str = "https://github.com/d31ma/YCKR/tree/develop/api";
    const OLD_SITE_ZIP_NAMES: [&'static str; 4] = [
        "tachyon-site-$",
        "tachyon-site-*",
        "tachyon-site-<",
        "tachyon-site\n",
    ];
    const SITE_DEPLOY_WORKFLOW: &'static str = ".github/workflows/site-deploy.yml";
    const SITE_DEPLOY_CONFIG: &'static str = ".github/site-deploy.json";
    const PUBLISH_WORKFLOW: &'static str = ".github/workflows/publish.yml";
    const KYCKR_RELEASE_BUILD: &'static str = "-p kyckr-cli --bin kyckr --features shipped";
    const NAMES_THE_RELEASE_NO_LONGER_SHIPS: [&'static str; 6] = [
        "SITE_ASSET_PREFIX",
        "asset: ty-",
        "tachyon-*.tar.gz",
        "install.sh",
        "install.ps1",
        "lifecycle-drill",
    ];
    const CHECKED_FOLDERS: [&'static str; 3] = [".github/workflows", "scripts", "docs"];
    const PACKAGE_FILE: &'static str = "package.json";
    const WORKFLOW_FOLDER: &'static str = ".github/workflows";
    const SCRIPT_FOLDERS: [&'static str; 2] = ["scripts/", "website/scripts/"];
    const SCRIPT_ENDINGS: [&'static str; 5] = [".mjs", ".js", ".sh", ".ps1", ".py"];
    const TOKEN_EDGES: [char; 7] = ['"', '\'', '`', ';', '(', ')', ','];
    const BUN_RUN: &'static str = "bun run ";

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn api_folder() -> PathBuf {
        Self::repository_root().join(Self::API_FOLDER)
    }

    fn entry_names(folder: &Path) -> Result<BTreeSet<String>, std::io::Error> {
        let mut names = BTreeSet::new();
        for entry in fs::read_dir(folder)? {
            names.insert(entry?.file_name().to_string_lossy().into_owned());
        }
        Ok(names)
    }

    fn text_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error> {
        for entry in fs::read_dir(folder)? {
            Self::add_text_file(entry?.path(), files)?;
        }
        Ok(())
    }

    fn add_text_file(path: PathBuf, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error> {
        if path.is_dir() {
            return Self::text_files(&path, files);
        }
        files.push(path);
        Ok(())
    }

    fn checked_files() -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Vec::new();
        for folder in Self::CHECKED_FOLDERS {
            Self::text_files(&Self::repository_root().join(folder), &mut files)?;
        }
        Ok(files)
    }

    fn old_zip_name_in(path: &Path) -> Option<&'static str> {
        let text = fs::read_to_string(path).ok()?;
        let text = text.replace("tachyon-site\r\n", "tachyon-site\n");
        Self::OLD_SITE_ZIP_NAMES
            .into_iter()
            .find(|name| text.contains(name))
    }

    fn readme_only() -> BTreeSet<String> {
        BTreeSet::from([String::from(Self::README_FILE)])
    }

    fn workflow_text(workflow: &str) -> Result<String, std::io::Error> {
        fs::read_to_string(Self::repository_root().join(workflow))
    }

    fn package_scripts() -> Result<serde_json::Map<String, serde_json::Value>, std::io::Error> {
        let text = fs::read_to_string(Self::repository_root().join(Self::PACKAGE_FILE))?;
        let package: serde_json::Value = serde_json::from_str(&text)?;
        Ok(package["scripts"].as_object().cloned().unwrap_or_default())
    }

    fn workflow_files() -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = Vec::new();
        Self::text_files(
            &Self::repository_root().join(Self::WORKFLOW_FOLDER),
            &mut files,
        )?;
        Ok(files)
    }

    fn script_paths_in(text: &str) -> Vec<String> {
        text.split_whitespace()
            .map(|token| token.trim_matches(Self::TOKEN_EDGES.as_slice()))
            .filter(|token| Self::is_script_path(token))
            .map(String::from)
            .collect()
    }

    fn is_script_path(token: &str) -> bool {
        let in_folder = Self::SCRIPT_FOLDERS
            .iter()
            .any(|folder| token.starts_with(folder));
        let has_ending = Self::SCRIPT_ENDINGS
            .iter()
            .any(|ending| token.ends_with(ending));
        in_folder && has_ending
    }

    fn missing_script_files(text: &str) -> Vec<String> {
        Self::script_paths_in(text)
            .into_iter()
            .filter(|path| !Self::repository_root().join(path).is_file())
            .collect()
    }

    fn bun_run_names(text: &str) -> Vec<String> {
        text.split(Self::BUN_RUN)
            .skip(1)
            .filter_map(|rest| rest.split_whitespace().next())
            .map(|name| name.trim_matches(Self::TOKEN_EDGES.as_slice()).to_string())
            .collect()
    }
}

#[test]
fn the_api_folder_holds_only_its_readme() -> Result<(), std::io::Error> {
    let names = RepositoryPolicy::entry_names(&RepositoryPolicy::api_folder())?;
    assert_eq!(names, RepositoryPolicy::readme_only());
    Ok(())
}

#[test]
fn the_api_readme_points_at_the_yckr_contracts() -> Result<(), std::io::Error> {
    let readme =
        fs::read_to_string(RepositoryPolicy::api_folder().join(RepositoryPolicy::README_FILE))?;
    assert!(
        readme.contains(RepositoryPolicy::YCKR_CONTRACTS),
        "api/README.md must link {}",
        RepositoryPolicy::YCKR_CONTRACTS
    );
    Ok(())
}

#[test]
fn the_repository_has_no_site_deploy_workflow() {
    let path = RepositoryPolicy::repository_root().join(RepositoryPolicy::SITE_DEPLOY_WORKFLOW);
    assert!(!path.exists(), "KWYCKR owns the site deploy workflow");
}

#[test]
fn the_repository_has_no_site_deploy_config() {
    let path = RepositoryPolicy::repository_root().join(RepositoryPolicy::SITE_DEPLOY_CONFIG);
    assert!(!path.exists(), "KWYCKR owns the site deploy config");
}

#[test]
fn the_publish_workflow_builds_kyckr_with_the_shipped_features() -> Result<(), std::io::Error> {
    let text = RepositoryPolicy::workflow_text(RepositoryPolicy::PUBLISH_WORKFLOW)?;
    assert!(
        text.contains(RepositoryPolicy::KYCKR_RELEASE_BUILD),
        "{} must build kyckr with {}",
        RepositoryPolicy::PUBLISH_WORKFLOW,
        RepositoryPolicy::KYCKR_RELEASE_BUILD
    );
    Ok(())
}

#[test]
fn the_publish_workflow_ships_no_site_zip_installer_or_old_executable() -> Result<(), std::io::Error>
{
    let text = RepositoryPolicy::workflow_text(RepositoryPolicy::PUBLISH_WORKFLOW)?;
    for name in RepositoryPolicy::NAMES_THE_RELEASE_NO_LONGER_SHIPS {
        assert!(
            !text.contains(name),
            "{} still names {name}",
            RepositoryPolicy::PUBLISH_WORKFLOW
        );
    }
    Ok(())
}

#[test]
fn no_workflow_script_or_doc_names_the_old_site_zip() -> Result<(), std::io::Error> {
    for path in RepositoryPolicy::checked_files()? {
        let found = RepositoryPolicy::old_zip_name_in(&path);
        assert_eq!(
            found,
            None,
            "{} still names the old site zip",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn every_package_script_names_only_script_files_that_exist() -> Result<(), std::io::Error> {
    for (name, command) in RepositoryPolicy::package_scripts()? {
        let missing = RepositoryPolicy::missing_script_files(command.as_str().unwrap_or_default());
        assert!(
            missing.is_empty(),
            "package.json script {name} names missing files {missing:?}"
        );
    }
    Ok(())
}

#[test]
fn every_workflow_names_only_script_files_that_exist() -> Result<(), std::io::Error> {
    for path in RepositoryPolicy::workflow_files()? {
        let missing = RepositoryPolicy::missing_script_files(&fs::read_to_string(&path)?);
        assert!(
            missing.is_empty(),
            "{} names missing files {missing:?}",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn every_workflow_runs_only_package_scripts_that_exist() -> Result<(), std::io::Error> {
    let scripts = RepositoryPolicy::package_scripts()?;
    for path in RepositoryPolicy::workflow_files()? {
        let names = RepositoryPolicy::bun_run_names(&fs::read_to_string(&path)?);
        let missing: Vec<String> = names
            .into_iter()
            .filter(|name| !scripts.contains_key(name))
            .collect();
        assert!(
            missing.is_empty(),
            "{} runs missing package scripts {missing:?}",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn the_script_check_finds_a_missing_file_and_skips_other_words() {
    let text =
        "node scripts/no-such-file.mjs --flag \"website/scripts/also-missing.sh\"; docs/a.md";
    assert_eq!(
        RepositoryPolicy::missing_script_files(text),
        vec![
            String::from("scripts/no-such-file.mjs"),
            String::from("website/scripts/also-missing.sh")
        ]
    );
}

#[test]
fn the_bun_run_check_reads_each_script_name() {
    let text = "run: bun run test:one\n  bun run \"test:two\" --flag";
    assert_eq!(
        RepositoryPolicy::bun_run_names(text),
        vec![String::from("test:one"), String::from("test:two")]
    );
}
