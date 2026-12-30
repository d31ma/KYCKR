use super::HandlerCancellation;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub(super) struct JobStopFile {
    path: Option<PathBuf>,
}

impl JobStopFile {
    const ENDING: &'static str = ".stop";

    pub(super) fn beside(progress: Option<&Path>) -> Self {
        Self {
            path: progress.map(Self::named_after),
        }
    }

    pub(super) async fn tells_during<T>(
        &self,
        run: impl Future<Output = T>,
        stop: &HandlerCancellation,
    ) -> T {
        self.remove();
        let result = self.create_on_stop(run, stop).await;
        self.remove();
        result
    }

    async fn create_on_stop<T>(
        &self,
        run: impl Future<Output = T>,
        stop: &HandlerCancellation,
    ) -> T {
        let mut run = Box::pin(run);
        tokio::select! {
            biased;
            () = stop.cancelled() => self.create(),
            result = &mut run => return result,
        }
        run.await
    }

    fn named_after(progress: &Path) -> PathBuf {
        let mut name = progress.as_os_str().to_owned();
        name.push(Self::ENDING);
        PathBuf::from(name)
    }

    fn create(&self) {
        let _made = self.path.as_ref().map(File::create_new);
    }

    fn remove(&self) {
        let _gone = self.path.as_ref().map(fs::remove_file);
    }
}
