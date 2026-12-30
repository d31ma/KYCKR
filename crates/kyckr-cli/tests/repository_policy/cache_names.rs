pub struct CacheNames;

impl CacheNames {
    const OLD_TOOL: [&'static str; 2] = ["tach", "yon"];
    const CACHE_MARKS: [&'static str; 3] = ["key: ", "/Cache/", "/.cache/"];

    pub fn old_in(workflow: &str) -> Vec<&str> {
        let old_tool = Self::OLD_TOOL.concat();
        workflow
            .lines()
            .map(str::trim)
            .filter(|line| Self::names_a_cache(line))
            .filter(|line| line.to_lowercase().contains(&old_tool))
            .collect()
    }

    fn names_a_cache(line: &str) -> bool {
        Self::CACHE_MARKS.iter().any(|mark| line.contains(mark))
    }
}
