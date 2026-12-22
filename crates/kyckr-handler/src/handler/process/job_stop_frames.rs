use crate::HandlerSource;
use std::path::Path;

pub(super) struct JobStopFrames;

impl JobStopFrames {
    const SWITCH: &'static str = "KYCKR_JOB_STOP_FRAMES";
    const LANGUAGE: &'static str = "go";

    pub(super) fn of(source: &HandlerSource, runs_job: bool) -> Option<&'static str> {
        let reads_stop = Path::new(source.relative_path())
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(Self::LANGUAGE));
        ([runs_job, reads_stop] == [true, true]).then_some(Self::SWITCH)
    }
}
