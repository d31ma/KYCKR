use super::folder_lock::FolderLock;
use super::record_file::RecordFile;
use super::{JobFailure, JobLimits, JobProgress, JobRecord, JobState};
use crate::settings::JobSettings;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use yckr_core::failure::Failure;

pub struct JobFolder {
    records: PathBuf,
    progress: PathBuf,
    _lock: File,
}

impl JobFolder {
    const RECORDS: &'static str = "records";
    const PROGRESS: &'static str = "progress";
    const PROGRESS_EXTENSION: &'static str = "json";
    const STOP_EXTENSION: &'static str = "json.stop";

    pub fn open(project: &Path, settings: &JobSettings) -> Result<Self, Failure> {
        let folder = project.join(&settings.folder);
        let records = folder.join(Self::RECORDS);
        fs::create_dir_all(&records).map_err(|error| JobFailure::folder(&records, &error))?;
        let progress = folder.join(Self::PROGRESS);
        fs::create_dir_all(&progress).map_err(|error| JobFailure::folder(&progress, &error))?;
        let lock = FolderLock::take(&folder)?;
        Ok(Self {
            records,
            progress,
            _lock: lock,
        })
    }

    pub fn save(&self, record: &JobRecord) -> Result<(), Failure> {
        RecordFile::write(&self.records, record)
    }

    #[must_use]
    pub fn progress_path(&self, id: &str) -> PathBuf {
        self.progress
            .join(id)
            .with_extension(Self::PROGRESS_EXTENSION)
    }

    #[must_use]
    pub fn live_progress(&self, mut record: JobRecord) -> JobRecord {
        record.progress = self.reported(&record);
        record
    }

    pub fn keep_progress(&self, record: &mut JobRecord) {
        record.progress = self.reported(record);
        let progress = self.progress_path(&record.id);
        let _stop_gone = fs::remove_file(progress.with_extension(Self::STOP_EXTENSION));
        let _gone = fs::remove_file(progress);
    }

    pub fn records(&self) -> Result<Vec<JobRecord>, Failure> {
        RecordFile::read_all(&self.records)
    }

    pub fn recover(&self, now: u64) -> Result<Vec<JobRecord>, Failure> {
        self.records()?
            .iter()
            .map(|record| self.recover_one(record, now))
            .collect()
    }

    pub fn has_room(&self, job: &str, limits: &JobLimits) -> Result<bool, Failure> {
        let records = self.records()?;
        let waiting = Self::count(&records, job, JobState::Waiting);
        let running = Self::count(&records, job, JobState::Running);
        Ok(limits.has_room(waiting, running))
    }

    pub fn remove(&self, record: &JobRecord) -> Result<(), Failure> {
        RecordFile::remove(&self.records, &record.id)
    }

    pub fn remove_old(&self, keep: u64) -> Result<usize, Failure> {
        let finished = Self::finished_oldest_first(self.records()?);
        let extra = finished.len().saturating_sub(Self::as_count(keep));
        finished[..extra]
            .iter()
            .try_for_each(|record| RecordFile::remove(&self.records, &record.id))?;
        Ok(extra)
    }

    fn reported(&self, record: &JobRecord) -> Option<JobProgress> {
        JobProgress::read(&self.progress_path(&record.id)).or_else(|| record.progress.clone())
    }

    fn recover_one(&self, record: &JobRecord, now: u64) -> Result<JobRecord, Failure> {
        let mut kept = record.clone();
        self.keep_progress(&mut kept);
        let interrupted = Self::interrupt_running(kept, now)?;
        let recovered = Self::restart_interrupted(interrupted, now)?;
        self.save_changed(record, &recovered)?;
        Ok(recovered)
    }

    fn interrupt_running(mut record: JobRecord, now: u64) -> Result<JobRecord, Failure> {
        if record.state == JobState::Running {
            record.change_to(JobState::Interrupted, now)?;
        }
        Ok(record)
    }

    fn restart_interrupted(mut record: JobRecord, now: u64) -> Result<JobRecord, Failure> {
        if (record.state, record.restart) == (JobState::Interrupted, true) {
            record.change_to(JobState::Waiting, now)?;
        }
        Ok(record)
    }

    fn save_changed(&self, before: &JobRecord, after: &JobRecord) -> Result<(), Failure> {
        if before == after {
            return Ok(());
        }
        self.save(after)
    }

    fn count(records: &[JobRecord], job: &str, state: JobState) -> usize {
        records
            .iter()
            .filter(|record| (record.state, record.job.as_str()) == (state, job))
            .count()
    }

    fn finished_oldest_first(records: Vec<JobRecord>) -> Vec<JobRecord> {
        let mut finished: Vec<JobRecord> = records
            .into_iter()
            .filter(|record| record.state.is_finished())
            .collect();
        finished.sort_by_key(|record| (record.ended, record.created));
        finished
    }

    fn as_count(keep: u64) -> usize {
        usize::try_from(keep).unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::JobFolder;
    use crate::records::{JobLimits, JobRecord, JobState};
    use crate::settings::JobSettings;
    use serde_json::json;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use tempfile::TempDir;

    const SECOND_SERVER: &str =
        "records::job_folder::tests::a_second_server_opens_the_folder_it_is_given";
    const SECOND_SERVER_PROJECT: &str = "SECOND_SERVER_PROJECT";
    const OPENED: &str = "the second server opened the folder";

    fn second_server(project: &Path) -> String {
        let output = Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", SECOND_SERVER, "--nocapture"])
            .env(SECOND_SERVER_PROJECT, project)
            .output()
            .expect("second server");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn opened_here(project: &Path) -> String {
        JobFolder::open(project, &settings(1000))
            .map_or_else(|failure| failure.to_string(), |_| OPENED.to_owned())
    }

    fn settings(keep: u64) -> JobSettings {
        JobSettings {
            folder: PathBuf::from("data/jobs"),
            keep,
        }
    }

    fn records_folder(project: &Path) -> PathBuf {
        project.join("data/jobs/records")
    }

    fn open(project: &TempDir) -> JobFolder {
        JobFolder::open(project.path(), &settings(1000)).expect("open")
    }

    fn record(id: &str, restart: bool) -> JobRecord {
        JobRecord::new(id.into(), "mirror".into(), restart, json!({}), 1)
    }

    fn saved_in(folder: &JobFolder, id: &str, restart: bool, path: &[JobState]) {
        let mut job = record(id, restart);
        for (step, state) in path.iter().enumerate() {
            job.change_to(*state, 2 + step as u64).expect("change");
        }
        folder.save(&job).expect("save");
    }

    fn state_of(records: &[JobRecord], id: &str) -> JobState {
        records
            .iter()
            .find(|job| job.id == id)
            .expect("record")
            .state
    }

    #[test]
    fn a_saved_record_reads_back() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        folder.save(&record("a1", false)).expect("save");
        assert_eq!(
            folder.records().expect("records"),
            vec![record("a1", false)]
        );
    }

    #[test]
    fn running_becomes_interrupted_at_start() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "a1", false, &[JobState::Running]);
        let recovered = folder.recover(50).expect("recover");
        assert_eq!(state_of(&recovered, "a1"), JobState::Interrupted);
        assert_eq!(
            state_of(&folder.records().expect("records"), "a1"),
            JobState::Interrupted
        );
    }

    #[test]
    fn restart_puts_it_back_to_waiting() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "a1", true, &[JobState::Running]);
        folder.recover(50).expect("recover");
        assert_eq!(
            state_of(&folder.records().expect("records"), "a1"),
            JobState::Waiting
        );
    }

    #[test]
    fn waiting_and_finished_jobs_stay_as_they_are_at_start() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "w", false, &[]);
        saved_in(&folder, "d", true, &[JobState::Running, JobState::Done]);
        let recovered = folder.recover(50).expect("recover");
        assert_eq!(state_of(&recovered, "w"), JobState::Waiting);
        assert_eq!(state_of(&recovered, "d"), JobState::Done);
    }

    #[test]
    fn waiting_jobs_stop_at_the_most_waiting() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        let limits =
            JobLimits::from_marker(&json!({ "mostseconds": 1, "mostwaiting": 2 })).expect("limits");
        saved_in(&folder, "a", false, &[]);
        assert!(folder.has_room("mirror", &limits).expect("room"));
        saved_in(&folder, "b", false, &[]);
        assert!(!folder.has_room("mirror", &limits).expect("room"));
        assert!(folder.has_room("other", &limits).expect("room"));
    }

    #[test]
    fn the_stop_file_of_a_job_is_removed_at_start() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "a1", true, &[JobState::Running]);
        let stop = project.path().join("data/jobs/progress/a1.json.stop");
        std::fs::write(&stop, "").expect("stop file");
        folder.recover(50).expect("recover");
        assert!(!stop.exists());
    }

    #[test]
    fn old_finished_jobs_are_removed_over_keep() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "old", false, &[JobState::Running, JobState::Done]);
        saved_in(&folder, "w", false, &[]);
        let mut newer = record("new", false);
        newer.change_to(JobState::Running, 90).expect("run");
        newer.change_to(JobState::Failed, 99).expect("fail");
        folder.save(&newer).expect("save");
        assert_eq!(folder.remove_old(1).expect("remove"), 1);
        let left: Vec<String> = folder
            .records()
            .expect("records")
            .into_iter()
            .map(|job| job.id)
            .collect();
        assert_eq!(left.len(), 2);
        assert!(left.contains(&"new".to_owned()));
        assert!(left.contains(&"w".to_owned()));
    }

    #[test]
    fn a_half_written_record_does_not_stop_the_start() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        saved_in(&folder, "good", false, &[JobState::Running]);
        let records = records_folder(project.path());
        std::fs::write(records.join("cut.json"), "{\"id\":\"cut\",\"job\":\"mi").expect("cut");
        std::fs::write(records.join("part.part"), "{").expect("part");
        let recovered = folder.recover(50).expect("recover");
        assert_eq!(recovered.len(), 1);
        assert_eq!(state_of(&recovered, "good"), JobState::Interrupted);
    }

    #[test]
    fn a_second_server_gets_ky2231() {
        let project = tempfile::tempdir().expect("project");
        let first = open(&project);
        let refused = second_server(project.path());
        drop(first);
        let free = second_server(project.path());
        assert!(refused.contains("KY2231"), "{refused}");
        assert!(free.contains(OPENED), "{free}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_lock_that_the_system_cannot_give_shows_the_system_error() {
        use std::os::fd::AsRawFd as _;

        let project = tempfile::tempdir().expect("project");
        let folder = project.path().join("data/jobs");
        std::fs::create_dir_all(&folder).expect("job folder");
        let (_reader, writer) = std::io::pipe().expect("pipe");
        let unlockable = format!("/dev/fd/{}", writer.as_raw_fd());
        std::os::unix::fs::symlink(unlockable, folder.join("server.lock")).expect("lock file");
        let refused = opened_here(project.path());
        assert!(refused.contains("KY2232"), "{refused}");
        assert!(refused.contains("cannot be locked"), "{refused}");
        assert!(refused.contains("Operation not supported"), "{refused}");
    }

    #[test]
    fn a_second_server_opens_the_folder_it_is_given() {
        if let Some(project) = std::env::var_os(SECOND_SERVER_PROJECT) {
            println!("{}", opened_here(Path::new(&project)));
        }
    }

    #[test]
    fn the_folder_is_free_again_when_the_first_server_ends() {
        let project = tempfile::tempdir().expect("project");
        drop(open(&project));
        assert!(JobFolder::open(project.path(), &settings(1000)).is_ok());
    }

    #[test]
    fn a_save_leaves_no_part_file() {
        let project = tempfile::tempdir().expect("project");
        let folder = open(&project);
        folder.save(&record("a1", false)).expect("save");
        folder.save(&record("a1", true)).expect("save again");
        let names: Vec<String> = std::fs::read_dir(records_folder(project.path()))
            .expect("list")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, vec!["a1.json".to_owned()]);
    }
}
