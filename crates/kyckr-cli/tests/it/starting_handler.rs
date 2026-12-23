#![allow(clippy::expect_used)]

use crate::process_tree::ProcessTree;
use crate::store_timing::RunningServer;
use std::time::{Duration, Instant};

pub struct StartingHandler;

impl StartingHandler {
    const START_LIMIT: Duration = Duration::from_mins(1);
    const START_POLL: Duration = Duration::from_millis(20);
    const HANDLER_MARK: &'static str = "KYCKR_HANDLER_PROTOCOL=1";

    pub fn first_seen(server: &RunningServer) -> Vec<u32> {
        let started = Instant::now();
        let mut found = Self::marked(server);
        while found.is_empty() && started.elapsed() < Self::START_LIMIT {
            std::thread::sleep(Self::START_POLL);
            found = Self::marked(server);
        }
        found
    }

    fn marked(server: &RunningServer) -> Vec<u32> {
        let serving = server.child.id();
        let mut pids = ProcessTree::with_descendants(serving).expect("process tree");
        pids.retain(|pid| *pid != serving && Self::is_handler(*pid));
        pids
    }

    fn is_handler(pid: u32) -> bool {
        ProcessTree::arguments_and_environment(pid)
            .is_ok_and(|text| text.contains(Self::HANDLER_MARK))
    }
}
