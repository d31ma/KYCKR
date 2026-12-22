#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use std::path::Path;

struct MountedProject;

impl MountedProject {
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const CONTENT: &'static str = "0123456789abcdefghij";
    const RANGE: &'static str = "Range: bytes=2-5\r\n";
    const FILES: [(&'static str, &'static str); 3] = [
        ("server/roles/Reader.js", "export default class Reader {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return { user: 'reader', roles: ['Reader'] }\n  }\n}\n",
        ),
        (
            "server/controllers/DriveController.js",
            "@RequestRoute(\"/drive\")\n@Allow(Reader)\nexport class DriveController {\n  /** @returns {string} */\n  @GetRoute\n  @FileAnswer(\"drives\")\n  getFile(@FromHeader(\"x-path\") path) {\n    return path\n  }\n}\n",
        ),
    ];

    fn node_is_available() -> bool {
        let found = ProgramProbe::answers(Self::NODE, Self::VERSION_FLAG);
        Toolchain::checked(Self::NODE, found)
    }

    fn write(root: &Path, entry: &serde_json::Value) {
        for (relative, source) in Self::FILES {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
        let application = serde_json::json!({ "handlers": { "files": { "drives": entry } } });
        std::fs::write(
            root.join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
    }

    fn get(path: &str, extra: &str) -> String {
        format!(
            "GET /drive HTTP/1.1\r\nHost: localhost\r\nx-key: open\r\nx-path: {path}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    async fn start(entry: &serde_json::Value) -> (tempfile::TempDir, BackendServer) {
        let project = tempfile::tempdir().expect("project");
        Self::write(project.path(), entry);
        let server = BackendServer::start(project.path(), ServerKind::Development).await;
        (project, server)
    }

    fn make_drive(folder: &Path) {
        std::fs::create_dir_all(folder.join("photos")).expect("drive");
        std::fs::write(folder.join("photos/a.txt"), Self::CONTENT).expect("file");
    }

    fn status(answer: &str) -> &str {
        answer.get(9..12).expect("status")
    }

    fn body(answer: &str) -> &str {
        answer.split_once("\r\n\r\n").expect("HTTP answer").1
    }
}

#[tokio::test]
async fn a_drive_mounted_under_the_parent_after_start_is_sent_with_a_range() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    let (_project, server) =
        MountedProject::start(&serde_json::json!({ "folder": parent.path() })).await;
    let before = server
        .exchange(&MountedProject::get(
            "drive1/photos/a.txt",
            MountedProject::RANGE,
        ))
        .await;
    MountedProject::make_drive(&parent.path().join("drive1"));
    let after = server
        .exchange(&MountedProject::get(
            "drive1/photos/a.txt",
            MountedProject::RANGE,
        ))
        .await;
    server.stop().await;
    assert_eq!(MountedProject::status(&before), "404", "{before}");
    assert_eq!(MountedProject::status(&after), "206", "{after}");
    assert_eq!(MountedProject::body(&after), "2345");
}

#[tokio::test]
async fn a_folder_marked_mountlater_may_be_missing_at_start_and_is_served_once_it_appears() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    let drive = parent.path().join("drive2");
    let entry = serde_json::json!({ "folder": drive, "mountlater": true });
    let (_project, server) = MountedProject::start(&entry).await;
    let before = server
        .exchange(&MountedProject::get("photos/a.txt", ""))
        .await;
    MountedProject::make_drive(&drive);
    let after = server
        .exchange(&MountedProject::get("photos/a.txt", MountedProject::RANGE))
        .await;
    std::fs::remove_dir_all(&drive).expect("unmount");
    let gone = server
        .exchange(&MountedProject::get("photos/a.txt", ""))
        .await;
    server.stop().await;
    assert_eq!(MountedProject::status(&before), "404", "{before}");
    assert_eq!(MountedProject::status(&after), "206", "{after}");
    assert_eq!(MountedProject::body(&after), "2345");
    assert_eq!(MountedProject::status(&gone), "404", "{gone}");
}

#[tokio::test]
async fn a_missing_folder_without_mountlater_still_stops_the_start() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    let project = tempfile::tempdir().expect("project");
    MountedProject::write(
        project.path(),
        &serde_json::json!({ "folder": parent.path().join("absent") }),
    );
    let text = BackendServer::bind(project.path(), ServerKind::Development)
        .await
        .err()
        .map(|failure| failure.to_string())
        .expect("refused");
    assert!(text.contains("KY2211"), "{text}");
}

#[cfg(unix)]
#[tokio::test]
async fn escapes_links_folders_and_missing_files_get_404_under_a_parent() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    let outside = tempfile::tempdir().expect("outside");
    std::fs::write(outside.path().join("secret.txt"), "secret").expect("secret");
    MountedProject::make_drive(&parent.path().join("drive3"));
    std::os::unix::fs::symlink(outside.path(), parent.path().join("drive3/out")).expect("link");
    std::os::unix::fs::symlink(outside.path(), parent.path().join("fake")).expect("link");
    let secret = outside.path().join("secret.txt");
    let paths = [
        String::from("drive3/../drive3/photos/a.txt"),
        String::from("../outside/secret.txt"),
        secret.to_str().expect("text").to_owned(),
        String::from("drive3/out/secret.txt"),
        String::from("fake/secret.txt"),
        String::from("drive3/photos"),
        String::from("drive3/photos/none.txt"),
    ];
    let (_project, server) =
        MountedProject::start(&serde_json::json!({ "folder": parent.path() })).await;
    let mut answers = Vec::new();
    for path in &paths {
        answers.push(server.exchange(&MountedProject::get(path, "")).await);
    }
    server.stop().await;
    for answer in &answers {
        assert_eq!(MountedProject::status(answer), "404", "{answer}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_swapped_in_for_a_mountlater_folder_gets_404() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    let outside = tempfile::tempdir().expect("outside");
    MountedProject::make_drive(outside.path());
    let drive = parent.path().join("drive4");
    let entry = serde_json::json!({ "folder": drive, "mountlater": true });
    let (_project, server) = MountedProject::start(&entry).await;
    std::os::unix::fs::symlink(outside.path(), &drive).expect("swapped link");
    let answer = server
        .exchange(&MountedProject::get("photos/a.txt", ""))
        .await;
    server.stop().await;
    assert_eq!(MountedProject::status(&answer), "404", "{answer}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_removed_while_it_is_sent_still_ends_with_its_full_length() {
    if !MountedProject::node_is_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("parent");
    MountedProject::make_drive(&parent.path().join("drive5"));
    let big = parent.path().join("drive5/big.bin");
    std::fs::write(&big, vec![b'x'; 4 * 1024 * 1024]).expect("big");
    let (_project, server) =
        MountedProject::start(&serde_json::json!({ "folder": parent.path() })).await;
    let head = server
        .head(&MountedProject::get("drive5/big.bin", ""))
        .await;
    std::fs::remove_file(&big).expect("remove");
    server.stop().await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-length: 4194304"),
        "{head}"
    );
}
