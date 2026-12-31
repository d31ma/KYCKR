pub struct WorkflowNames;

impl WorkflowNames {
    const OLD_NAMES: [[&'static str; 2]; 6] = [
        ["tach", "yon"],
        ["ta", "c"],
        ["yo", "n"],
        ["fy", "lo"],
        ["dy", "ckr"],
        ["t", "y"],
    ];
    const RUNNER_LABEL: &'static str = "\"self-hosted\"";

    pub fn old_in(workflow: &str) -> Vec<&str> {
        let old_names = Self::OLD_NAMES.map(|parts| parts.concat());
        workflow
            .lines()
            .map(str::trim)
            .filter(|line| !line.contains(Self::RUNNER_LABEL))
            .filter(|line| Self::holds_one_of(line, &old_names))
            .collect()
    }

    fn holds_one_of(line: &str, names: &[String]) -> bool {
        line.to_lowercase()
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .any(|word| names.iter().any(|name| name == word))
    }
}
