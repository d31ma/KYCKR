use std::path::Path;

pub struct GuidePaths;

impl GuidePaths {
    const STARTS: [&'static str; 3] = ["crates/", "docs/", "scripts/"];
    const PATH_MARKS: [char; 5] = ['_', '.', '/', '-', '*'];
    const LINK_START: &'static str = "](";
    const LINK_ENDS: [char; 3] = [')', '#', ' '];
    const ADDRESS_MARK: char = ':';
    const ANY_NAME: char = '*';
    const FENCE: &'static str = "```";

    pub fn missing(root: &Path, guide: &Path, markdown: &str) -> Vec<String> {
        let folder = guide.parent().unwrap_or(root);
        let mut missing = Self::repository_paths(markdown);
        missing.retain(|path| !Self::exists(root, path));
        let mut links = Self::links(&Self::without_code_blocks(markdown));
        links.retain(|link| !folder.join(link).exists());
        missing.extend(links);
        missing
    }

    fn repository_paths(markdown: &str) -> Vec<String> {
        markdown
            .split(Self::ends_a_path)
            .map(|path| path.trim_start_matches(Self::ANY_NAME))
            .map(|path| path.trim_end_matches(['.', '/', '-']))
            .filter(|path| Self::STARTS.iter().any(|start| path.starts_with(start)))
            .map(str::to_string)
            .collect()
    }

    fn ends_a_path(character: char) -> bool {
        !character.is_ascii_alphanumeric() && !Self::PATH_MARKS.contains(&character)
    }

    fn exists(root: &Path, path: &str) -> bool {
        match path.split_once(Self::ANY_NAME) {
            Some((start, _)) => Self::has_entry_that_starts_with(&root.join(start)),
            None => root.join(path).exists(),
        }
    }

    fn has_entry_that_starts_with(start: &Path) -> bool {
        let wanted = start.to_string_lossy();
        let folder = if wanted.ends_with('/') {
            start
        } else {
            start.parent().unwrap_or(start)
        };
        folder.read_dir().is_ok_and(|mut entries| {
            entries.any(|entry| {
                entry.is_ok_and(|entry| entry.path().to_string_lossy().starts_with(&*wanted))
            })
        })
    }

    fn without_code_blocks(markdown: &str) -> String {
        markdown
            .split(Self::FENCE)
            .step_by(2)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn links(markdown: &str) -> Vec<String> {
        markdown
            .split(Self::LINK_START)
            .skip(1)
            .filter_map(|rest| rest.split(Self::LINK_ENDS).next())
            .filter(|link| Self::is_repository_link(link))
            .map(str::to_string)
            .collect()
    }

    fn is_repository_link(link: &str) -> bool {
        !link.is_empty() && !link.contains(Self::ADDRESS_MARK)
    }
}
