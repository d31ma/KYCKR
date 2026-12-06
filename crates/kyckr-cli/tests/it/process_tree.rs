use std::error::Error;
use std::process::Command;
use std::time::{Duration, Instant};

pub(crate) struct ProcessTree;

impl ProcessTree {
    pub(crate) fn with_descendants(root: u32) -> Result<Vec<u32>, Box<dyn Error>> {
        let output = Command::new("ps").args(["-axo", "pid=,ppid="]).output()?;
        let pairs = Self::pairs(&String::from_utf8_lossy(&output.stdout));
        let mut found = vec![root];
        let mut index = 0;
        while index < found.len() {
            let parent = found[index];
            found.extend(Self::children(&pairs, parent));
            index += 1;
        }
        Ok(found)
    }

    pub(crate) fn running(pids: &[u32]) -> Result<Vec<u32>, Box<dyn Error>> {
        let output = Command::new("ps").args(["-axo", "pid=,ppid="]).output()?;
        let pairs = Self::pairs(&String::from_utf8_lossy(&output.stdout));
        Ok(pids
            .iter()
            .copied()
            .filter(|pid| pairs.iter().any(|(running, _parent)| running == pid))
            .collect())
    }

    pub(crate) fn left_running(pids: &[u32], limit: Duration) -> Result<Vec<u32>, Box<dyn Error>> {
        let started = Instant::now();
        let mut running = Self::running(pids)?;
        while !running.is_empty() && started.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(100));
            running = Self::running(pids)?;
        }
        Ok(running)
    }

    pub(crate) fn arguments_and_environment(pid: u32) -> Result<String, Box<dyn Error>> {
        let output = Command::new("ps")
            .args(["eww", "-o", "command=", "-p", &pid.to_string()])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn pairs(text: &str) -> Vec<(u32, u32)> {
        text.lines().filter_map(Self::pair).collect()
    }

    fn pair(line: &str) -> Option<(u32, u32)> {
        let mut fields = line.split_whitespace();
        let pid = fields.next()?.parse().ok()?;
        let parent = fields.next()?.parse().ok()?;
        Some((pid, parent))
    }

    fn children(pairs: &[(u32, u32)], parent: u32) -> Vec<u32> {
        pairs
            .iter()
            .filter(|(_pid, owner)| *owner == parent)
            .map(|(pid, _owner)| *pid)
            .collect()
    }
}
