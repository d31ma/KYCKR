use super::TopicFolder;
use crate::Failure;
use cap_fs_ext::DirExt as _;
use cap_std::fs::Dir;
use yckr_source::old_topic_logs::OldTopicLogs;

pub(crate) struct TopicLogMove;

impl TopicLogMove {
    const NOT_MOVED: &'static str = "Old topic logs in .tachyon/topics cannot be moved; move them to the topic log folder by hand.";

    pub(crate) fn run(project: &Dir, folder: &TopicFolder) -> Result<(), Failure> {
        let old = OldTopicLogs::old_logs(project).map_err(TopicFolder::failure)?;
        old.map(|(old, names)| Self::move_from(project, old, &names, folder))
            .transpose()
            .map_err(TopicFolder::failure)?;
        Ok(())
    }

    fn move_from(
        project: &Dir,
        old: Dir,
        names: &[String],
        folder: &TopicFolder,
    ) -> Result<(), &'static str> {
        let new = folder.create()?;
        let waiting = Self::names_to_move(&new, names, folder)?;
        Self::move_each(&old, &new, &waiting)?;
        drop(old);
        Self::finish(project, &waiting, folder);
        Ok(())
    }

    fn names_to_move(
        new: &Dir,
        names: &[String],
        folder: &TopicFolder,
    ) -> Result<Vec<String>, &'static str> {
        if OldTopicLogs::log_names(new)?.is_empty() {
            return Ok(names.to_vec());
        }
        eprintln!(
            "Topic logs stay in {} because {} already holds topic logs; merge them by hand.",
            OldTopicLogs::OLD_LOCATION,
            folder.location()
        );
        Ok(Vec::new())
    }

    fn move_each(old: &Dir, new: &Dir, names: &[String]) -> Result<(), &'static str> {
        for name in names {
            old.rename(name, new, name).map_err(|_| Self::NOT_MOVED)?;
        }
        Ok(())
    }

    fn finish(project: &Dir, moved: &[String], folder: &TopicFolder) {
        if moved.is_empty() {
            return;
        }
        let _kept_when_not_empty = project
            .open_dir_nofollow(OldTopicLogs::OLD_PARENT)
            .and_then(|parent| parent.remove_dir(OldTopicLogs::OLD_NAME));
        eprintln!(
            "Moved {} topic logs from {} to {}. .tachyon/ now holds only generated files and is safe to delete.",
            moved.len(),
            OldTopicLogs::OLD_LOCATION,
            folder.location()
        );
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::super::TopicFolder;
    use super::TopicLogMove;
    use cap_std::fs::Dir;
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    fn run(root: &Path) {
        let project =
            Arc::new(Dir::open_ambient_dir(root, cap_std::ambient_authority()).expect("project"));
        let folder = TopicFolder::resolve(Arc::clone(&project), None).expect("folder");
        TopicLogMove::run(&project, &folder).expect("moved");
    }

    #[test]
    fn old_logs_move_to_the_topic_folder_once() {
        let root = tempfile::tempdir().expect("root");
        let old = root.path().join(".tachyon/topics");
        fs::create_dir_all(&old).expect("old folder");
        fs::write(old.join("order-placed.jsonl"), "{\"id\":1}\n").expect("old log");
        assert_eq!(
            yckr_source::old_topic_logs::OldTopicLogs::migration_findings(root.path()).len(),
            1
        );
        run(root.path());
        let moved = fs::read_to_string(root.path().join("data/topics/order-placed.jsonl"))
            .expect("moved log");
        assert_eq!(moved, "{\"id\":1}\n");
        assert!(!old.exists());
        assert!(
            yckr_source::old_topic_logs::OldTopicLogs::migration_findings(root.path()).is_empty()
        );
        fs::create_dir_all(&old).expect("old folder again");
        fs::write(old.join("order-placed.jsonl"), "{\"id\":2}\n").expect("second old log");
        run(root.path());
        let kept = fs::read_to_string(root.path().join("data/topics/order-placed.jsonl"))
            .expect("kept log");
        assert_eq!(kept, "{\"id\":1}\n");
        assert!(old.join("order-placed.jsonl").is_file());
    }

    #[test]
    fn a_project_without_old_logs_gets_no_folder() {
        let root = tempfile::tempdir().expect("root");
        run(root.path());
        assert!(!root.path().join("data").exists());
        assert!(
            yckr_source::old_topic_logs::OldTopicLogs::migration_findings(root.path()).is_empty()
        );
    }
}
