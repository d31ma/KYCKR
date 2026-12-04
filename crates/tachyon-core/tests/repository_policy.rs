use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct RepositoryPolicy;

impl RepositoryPolicy {
    const API_FOLDER: &'static str = "api";
    const README_FILE: &'static str = "README.md";
    const YCKR_CONTRACTS: &'static str = "https://github.com/d31ma/YCKR/tree/develop/api";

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
