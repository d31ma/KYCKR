use super::{BodyFile, BodyFiles, BodyRefusal};
use std::fs::File;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

pub struct BodyFileReceiver {
    files: Arc<BodyFiles>,
    file: File,
    guard: BodyFile,
    length: Option<u64>,
    written: u64,
    started: Instant,
    last: Instant,
    next_disk_check: u64,
}

impl BodyFileReceiver {
    #[must_use]
    pub fn new(files: Arc<BodyFiles>, file: File, guard: BodyFile, now: Instant) -> Self {
        Self {
            files,
            file,
            guard,
            length: None,
            written: 0,
            started: now,
            last: now,
            next_disk_check: BodyFiles::STEP,
        }
    }

    #[must_use]
    pub fn expecting(mut self, length: Option<u64>) -> Self {
        self.length = length;
        self
    }

    pub fn write(&mut self, chunk: &[u8], now: Instant) -> Result<(), BodyRefusal> {
        let size = chunk.len() as u64;
        self.check_size(size)?;
        self.make_room(size)?;
        self.file.write_all(chunk).map_err(BodyRefusal::failed)?;
        self.written += size;
        self.last = now;
        self.check_disk()
    }

    pub fn check_time(&self, now: Instant) -> Result<(), BodyRefusal> {
        self.check_idle(now)?;
        self.check_rate(now)
    }

    pub fn finish(mut self) -> Result<BodyFile, BodyRefusal> {
        self.check_complete()?;
        self.file.flush().map_err(BodyRefusal::failed)?;
        Ok(self.guard)
    }

    #[must_use]
    pub fn written(&self) -> u64 {
        self.written
    }

    #[must_use]
    pub fn file(&self) -> &BodyFile {
        &self.guard
    }

    fn limit(&self) -> u64 {
        self.length
            .unwrap_or(self.files.max_bytes())
            .min(self.files.max_bytes())
    }

    fn check_size(&self, size: u64) -> Result<(), BodyRefusal> {
        if self.written + size > self.limit() {
            return Err(BodyRefusal::too_large());
        }
        Ok(())
    }

    fn make_room(&mut self, size: u64) -> Result<(), BodyRefusal> {
        let needed = self.written + size;
        let reserved = self.guard.ticket().reserved();
        if needed <= reserved {
            return Ok(());
        }
        let step = BodyFiles::STEP.max(needed - reserved);
        self.guard.ticket_mut().grow(step)
    }

    fn check_disk(&mut self) -> Result<(), BodyRefusal> {
        let due = self.written >= self.next_disk_check;
        self.next_disk_check += BodyFiles::STEP * u64::from(due);
        let available = self.files.available_when(due)?;
        self.files.check_room(available)
    }

    fn check_idle(&self, now: Instant) -> Result<(), BodyRefusal> {
        if now.saturating_duration_since(self.last) > self.files.idle() {
            return Err(BodyRefusal::too_slow());
        }
        Ok(())
    }

    fn check_rate(&self, now: Instant) -> Result<(), BodyRefusal> {
        let late = now
            .saturating_duration_since(self.started)
            .saturating_sub(self.files.idle());
        let expected = late.as_secs().saturating_mul(self.files.slowest_bytes());
        if self.written < expected {
            return Err(BodyRefusal::too_slow());
        }
        Ok(())
    }

    fn check_complete(&self) -> Result<(), BodyRefusal> {
        if self.written < self.length.unwrap_or(0) {
            return Err(BodyRefusal::incomplete());
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::err_expect)]
mod tests {
    use crate::bodies::{BodyFileSettings, BodyFiles, DiskSpace, FreeSpace};
    use serde_json::json;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct FakeDisk {
        free: u64,
    }

    impl DiskSpace for FakeDisk {
        fn available(&self, _folder: &Path) -> std::io::Result<u64> {
            Ok(self.free)
        }
    }

    fn settings(folder: &Path, extra: &serde_json::Value) -> BodyFileSettings {
        let mut bodyfile = json!({ "folder": folder.to_str().expect("text"), "maxbytes": 1000,
            "totalbytes": 3000, "freebytes": 0, "mostatonce": 2, "idleseconds": 5,
            "slowestbytes": 10 });
        for (key, value) in extra.as_object().expect("object") {
            bodyfile[key] = value.clone();
        }
        BodyFileSettings::from_document(&json!({ "yon": { "handlers": { "bodyfile": bodyfile } } }))
            .expect("settings")
    }

    fn files(folder: &Path, extra: &serde_json::Value) -> Arc<BodyFiles> {
        BodyFiles::start(&settings(folder, extra), Box::new(FreeSpace)).expect("files")
    }

    fn file_count(files: &BodyFiles) -> usize {
        std::fs::read_dir(files.run()).expect("run").count() - 1
    }

    #[test]
    fn the_file_holds_the_exact_bytes() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(7), now).expect("receiver");
        receiver.write(b"abc", now).expect("first");
        receiver.write(b"\0\xffxy", now).expect("second");
        let file = receiver.finish().expect("file");
        assert_eq!(std::fs::read(file.path()).expect("read"), b"abc\0\xffxy");
    }

    #[test]
    fn a_body_without_a_length_is_received() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(None, now).expect("receiver");
        receiver.write(&[7_u8; 1000], now).expect("write");
        let file = receiver.finish().expect("file");
        assert_eq!(std::fs::metadata(file.path()).expect("file").len(), 1000);
    }

    #[test]
    fn a_length_over_maxbytes_is_413_before_any_file() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let refusal = files
            .receive(Some(1001), Instant::now())
            .err()
            .expect("refused");
        assert_eq!(refusal.status(), 413);
        assert_eq!(file_count(&files), 0);
    }

    #[test]
    fn counting_past_maxbytes_is_413_and_removes_the_file() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(None, now).expect("receiver");
        receiver.write(&[1_u8; 600], now).expect("first");
        let refusal = receiver.write(&[1_u8; 401], now).err().expect("refused");
        assert_eq!(refusal.status(), 413);
        drop(receiver);
        assert_eq!(file_count(&files), 0);
    }

    #[test]
    fn more_bytes_than_the_length_is_413() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(3), now).expect("receiver");
        assert_eq!(
            receiver
                .write(b"abcd", now)
                .err()
                .expect("refused")
                .status(),
            413
        );
    }

    #[test]
    fn all_places_used_is_503() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let _first = files.receive(Some(10), now).expect("first");
        let _second = files.receive(Some(10), now).expect("second");
        assert_eq!(
            files.receive(Some(10), now).err().expect("busy").status(),
            503
        );
    }

    #[test]
    fn the_total_size_used_is_503() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({ "mostatonce": 9, "totalbytes": 1500 }));
        let now = Instant::now();
        let _first = files.receive(Some(1000), now).expect("first");
        assert_eq!(
            files.receive(Some(600), now).err().expect("busy").status(),
            503
        );
        assert!(files.receive(Some(500), now).is_ok());
    }

    #[test]
    fn a_nearly_full_disk_is_507() {
        let base = tempfile::tempdir().expect("base");
        let settings = settings(base.path(), &json!({ "freebytes": 100 }));
        let disk = FakeDisk {
            free: BodyFiles::STEP + 99,
        };
        let files = BodyFiles::start(&settings, Box::new(disk)).expect("files");
        let refusal = files
            .receive(Some(10), Instant::now())
            .err()
            .expect("refused");
        assert_eq!(refusal.status(), 507);
        assert_eq!(files.space().in_use(), (0, 0));
    }

    #[test]
    fn a_disk_with_room_is_accepted() {
        let base = tempfile::tempdir().expect("base");
        let settings = settings(base.path(), &json!({ "freebytes": 100 }));
        let disk = FakeDisk {
            free: BodyFiles::STEP + 100,
        };
        let files = BodyFiles::start(&settings, Box::new(disk)).expect("files");
        assert!(files.receive(Some(10), Instant::now()).is_ok());
    }

    #[test]
    fn an_idle_sender_is_408() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let receiver = files.receive(None, now).expect("receiver");
        assert!(receiver.check_time(now + Duration::from_secs(5)).is_ok());
        let refusal = receiver
            .check_time(now + Duration::from_secs(6))
            .err()
            .expect("refused");
        assert_eq!(refusal.status(), 408);
    }

    #[test]
    fn a_slow_sender_is_408() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let start = Instant::now();
        let mut receiver = files.receive(None, start).expect("receiver");
        let later = start + Duration::from_secs(9);
        receiver.write(&[1_u8; 39], later).expect("write");
        assert_eq!(
            receiver.check_time(later).err().expect("slow").status(),
            408
        );
        receiver.write(&[1_u8; 1], later).expect("write");
        assert!(receiver.check_time(later).is_ok());
    }

    #[test]
    fn a_short_body_is_400_and_leaves_no_file() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(5), now).expect("receiver");
        receiver.write(b"ab", now).expect("write");
        assert_eq!(receiver.finish().err().expect("short").status(), 400);
        assert_eq!(file_count(&files), 0);
        assert_eq!(files.space().in_use(), (0, 0));
    }

    #[test]
    fn a_disconnect_leaves_no_file() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(5), now).expect("receiver");
        receiver.write(b"ab", now).expect("write");
        assert_eq!(file_count(&files), 1);
        drop(receiver);
        assert_eq!(file_count(&files), 0);
        assert_eq!(files.space().in_use(), (0, 0));
    }

    #[test]
    fn the_answer_drop_removes_the_file() {
        let base = tempfile::tempdir().expect("base");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(2), now).expect("receiver");
        receiver.write(b"ab", now).expect("write");
        let file = receiver.finish().expect("file");
        let path = file.path().to_path_buf();
        drop(file);
        assert!(!path.exists());
        assert_eq!(files.space().in_use(), (0, 0));
    }

    #[test]
    fn a_moved_file_is_not_an_error() {
        let base = tempfile::tempdir().expect("base");
        let target = tempfile::tempdir().expect("target");
        let files = files(base.path(), &json!({}));
        let now = Instant::now();
        let mut receiver = files.receive(Some(2), now).expect("receiver");
        receiver.write(b"ab", now).expect("write");
        let file = receiver.finish().expect("file");
        let moved = target.path().join("kept");
        std::fs::rename(file.path(), &moved).expect("move");
        drop(file);
        assert_eq!(std::fs::read(moved).expect("read"), b"ab");
    }

    #[test]
    fn no_folder_setting_is_refused() {
        let settings = BodyFileSettings::from_document(&json!({})).expect("settings");
        let text = BodyFiles::start(&settings, Box::new(FreeSpace))
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("handlers.bodyfile.folder"), "{text}");
    }

    #[cfg(unix)]
    fn resident_kib() -> u64 {
        let output = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .expect("ps");
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("number")
    }

    #[cfg(unix)]
    #[test]
    fn one_gib_grows_memory_by_less_than_32_mib() {
        let base = tempfile::tempdir().expect("base");
        let gib: u64 = 1 << 30;
        let files = files(base.path(), &json!({ "maxbytes": gib, "totalbytes": gib }));
        let chunk = vec![5_u8; 64 << 10];
        let before = resident_kib();
        let now = Instant::now();
        let mut receiver = files.receive(None, now).expect("receiver");
        for _ in 0..(gib / chunk.len() as u64) {
            receiver.write(&chunk, now).expect("write");
        }
        let file = receiver.finish().expect("file");
        let after = resident_kib();
        assert_eq!(std::fs::metadata(file.path()).expect("file").len(), gib);
        assert!(
            after.saturating_sub(before) < 32 << 10,
            "{before} -> {after} KiB"
        );
    }
}
