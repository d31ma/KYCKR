use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct RepositoryPolicy;

impl RepositoryPolicy {
    const API_FOLDER: &'static str = "api";
    const README_FILE: &'static str = "README.md";
    const YCKR_CONTRACTS: &'static str = "https://github.com/d31ma/YCKR/tree/develop/api";
    const SITE_PREFIX_LINE: &'static str = "SITE_ASSET_PREFIX: kyckr-site";
    const OLD_SITE_ZIP_NAMES: [&'static str; 4] = [
        "tachyon-site-$",
        "tachyon-site-*",
        "tachyon-site-<",
        "tachyon-site\n",
    ];
    const SITE_WORKFLOWS: [&'static str; 2] = [
        ".github/workflows/publish.yml",
        ".github/workflows/site-deploy.yml",
    ];
    const CHECKED_FOLDERS: [&'static str; 3] = [".github/workflows", "scripts", "docs"];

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
fn the_site_workflows_name_the_kyckr_site_prefix() -> Result<(), std::io::Error> {
    for workflow in RepositoryPolicy::SITE_WORKFLOWS {
        let text = fs::read_to_string(RepositoryPolicy::repository_root().join(workflow))?;
        assert!(
            text.contains(RepositoryPolicy::SITE_PREFIX_LINE),
            "{workflow} must set {}",
            RepositoryPolicy::SITE_PREFIX_LINE
        );
    }
    Ok(())
}

#[test]
fn the_publish_workflow_writes_the_site_zip_only_through_the_prefix() -> Result<(), std::io::Error>
{
    let text = fs::read_to_string(
        RepositoryPolicy::repository_root().join(RepositoryPolicy::SITE_WORKFLOWS[0]),
    )?;
    assert!(text.contains("zip_name=\"${SITE_ASSET_PREFIX}-${VERSION}.zip\""));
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
