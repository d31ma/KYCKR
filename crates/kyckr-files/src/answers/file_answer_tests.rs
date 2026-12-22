#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{
    ByteRange, ContentKind, FileAnswer, FileBody, FileRefusal, FileReply, FileRequest, FileRoot,
    PathCheck, RangeChoice, SafetyHeaders, Validators,
};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

const TEXT: &[u8] = b"0123456789";

fn folder() -> TempDir {
    let folder = tempfile::tempdir().expect("folder");
    fs::write(folder.path().join("data.bin"), TEXT).expect("write");
    fs::write(folder.path().join("empty.bin"), b"").expect("write");
    fs::create_dir(folder.path().join("inner")).expect("inner");
    fs::write(folder.path().join("inner/page.html"), b"<p>").expect("write");
    folder
}

fn root(folder: &Path) -> FileRoot {
    FileRoot {
        folder: folder.to_path_buf(),
        inline: false,
        mount_later: false,
        active_types: false,
    }
}

fn shaped(folder: &Path, inline: bool, active_types: bool) -> FileRoot {
    FileRoot {
        inline,
        active_types,
        ..root(folder)
    }
}

fn windows(text: &str) -> Result<std::path::PathBuf, FileRefusal> {
    PathCheck::relative_on(text, true)
}

fn elsewhere(text: &str) -> Result<std::path::PathBuf, FileRefusal> {
    PathCheck::relative_on(text, false)
}

fn passive(name: &str) -> Vec<(String, String)> {
    SafetyHeaders::for_file(name, false, &ContentKind::choose(name, None, false))
}

fn ask(folder: &Path, path: &str, request: &FileRequest) -> FileReply {
    FileAnswer::prepare(&root(folder), path, request).expect("reply")
}

fn refused(folder: &Path, path: &str) -> FileRefusal {
    FileAnswer::prepare(&root(folder), path, &FileRequest::default())
        .err()
        .expect("refused")
}

fn ranged(range: &str) -> FileRequest {
    FileRequest {
        range: Some(String::from(range)),
        ..FileRequest::default()
    }
}

fn all_bytes(reply: FileReply) -> Vec<u8> {
    let mut body: FileBody = reply.body.expect("body");
    let mut bytes = Vec::new();
    while let Some(piece) = body.read_piece().expect("piece") {
        bytes.extend(piece);
    }
    bytes
}

#[test]
fn parent_steps_are_refused() {
    let folder = folder();
    assert!(refused(folder.path(), "../data.bin").reason.contains(".."));
    assert!(
        refused(folder.path(), "inner/../data.bin")
            .reason
            .contains("..")
    );
}

#[test]
fn absolute_paths_are_refused() {
    let folder = folder();
    let absolute = folder.path().join("data.bin");
    let text = absolute.to_str().expect("text");
    assert!(refused(folder.path(), text).reason.contains("absolute"));
}

#[test]
fn windows_absolute_paths_are_refused_as_absolute() {
    let reason = |text: &str| windows(text).expect_err("refused").reason;
    assert!(reason("C:\\Windows\\win.ini").contains("absolute"));
    assert!(reason("C:/Windows/win.ini").contains("absolute"));
    assert!(reason("\\\\server\\share\\data.bin").contains("absolute"));
    assert!(reason("\\Windows\\win.ini").contains("absolute"));
    assert!(reason("//server/share/data.bin").contains("absolute"));
    assert!(reason("\\\\?\\C:\\data.bin").contains("absolute"));
    assert!(reason("/etc/passwd").contains("absolute"));
}

#[test]
fn empty_and_dot_parts_are_refused() {
    let folder = folder();
    refused(folder.path(), "");
    refused(folder.path(), "./data.bin");
    refused(folder.path(), "inner//page.html");
}

#[test]
fn windows_drive_and_backslash_paths_are_refused() {
    assert!(windows("C:/Windows/win.ini").is_err());
    assert!(windows("C:data.bin").is_err());
    assert!(windows("inner\\..\\data.bin").is_err());
    assert!(windows("data.bin:stream").is_err());
}

#[test]
fn windows_device_names_are_refused() {
    assert!(windows("NUL").is_err());
    assert!(windows("inner/con.txt").is_err());
    assert!(windows("com1").is_err());
    assert!(windows("lpt9.log").is_err());
    assert!(windows("data.").is_err());
    assert!(windows("data ").is_err());
    assert!(windows("console.txt").is_ok());
}

#[test]
fn a_folder_is_refused() {
    let folder = folder();
    assert!(refused(folder.path(), "inner").reason.contains("folder"));
}

#[test]
fn a_missing_file_is_refused() {
    let folder = folder();
    refused(folder.path(), "missing.bin");
}

#[test]
fn a_missing_root_is_refused() {
    let folder = folder();
    let gone = folder.path().join("gone");
    let reply = FileAnswer::prepare(&root(&gone), "data.bin", &FileRequest::default());
    assert!(reply.is_err());
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_is_refused() {
    let folder = folder();
    let outside = tempfile::tempdir().expect("outside");
    fs::write(outside.path().join("secret.txt"), b"secret").expect("write");
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        folder.path().join("out.txt"),
    )
    .expect("link");
    std::os::unix::fs::symlink(outside.path(), folder.path().join("outdir")).expect("link");
    refused(folder.path(), "out.txt");
    refused(folder.path(), "outdir/secret.txt");
}

#[cfg(unix)]
#[test]
fn a_link_that_stays_inside_is_served() {
    let folder = folder();
    std::os::unix::fs::symlink("data.bin", folder.path().join("alias.bin")).expect("link");
    let reply = ask(folder.path(), "alias.bin", &FileRequest::default());
    assert_eq!(all_bytes(reply), TEXT);
}

#[cfg(unix)]
#[test]
fn a_pipe_is_refused_without_blocking() {
    let folder = folder();
    let status = std::process::Command::new("mkfifo")
        .arg(folder.path().join("pipe"))
        .status()
        .expect("mkfifo");
    assert!(status.success());
    assert!(refused(folder.path(), "pipe").reason.contains("pipe"));
}

#[cfg(unix)]
#[test]
fn a_pipe_swapped_in_after_the_look_is_refused_without_blocking() {
    let folder = folder();
    let status = std::process::Command::new("mkfifo")
        .arg(folder.path().join("pipe"))
        .status()
        .expect("mkfifo");
    assert!(status.success());
    let root = cap_std::fs::Dir::open_ambient_dir(folder.path(), cap_std::ambient_authority())
        .expect("root");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let refused = crate::answers::OpenedFile::open_checked(&root, Path::new("pipe")).is_err();
        sender.send(refused).expect("send");
    });
    let refused = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the open did not block");
    assert!(refused);
}

#[cfg(unix)]
#[test]
fn a_device_link_is_refused() {
    let folder = folder();
    std::os::unix::fs::symlink("/dev/null", folder.path().join("null")).expect("link");
    refused(folder.path(), "null");
}

#[test]
fn a_whole_file_is_sent_with_200() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &FileRequest::default());
    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("content-length"), Some("10"));
    assert_eq!(reply.header("accept-ranges"), Some("bytes"));
    assert!(reply.header("content-range").is_none());
    assert_eq!(all_bytes(reply), TEXT);
}

#[test]
fn the_first_bytes_give_206() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=0-3"));
    assert_eq!(reply.status, 206);
    assert_eq!(reply.header("content-range"), Some("bytes 0-3/10"));
    assert_eq!(reply.header("content-length"), Some("4"));
    assert_eq!(all_bytes(reply), b"0123");
}

#[test]
fn middle_bytes_give_206() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=4-6"));
    assert_eq!(reply.header("content-range"), Some("bytes 4-6/10"));
    assert_eq!(all_bytes(reply), b"456");
}

#[test]
fn the_last_bytes_give_206() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=-3"));
    assert_eq!(reply.header("content-range"), Some("bytes 7-9/10"));
    assert_eq!(all_bytes(reply), b"789");
}

#[test]
fn an_open_end_runs_to_the_last_byte() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=8-"));
    assert_eq!(reply.header("content-range"), Some("bytes 8-9/10"));
    assert_eq!(all_bytes(reply), b"89");
}

#[test]
fn an_end_past_the_file_is_cut_to_the_file() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=5-500"));
    assert_eq!(reply.header("content-range"), Some("bytes 5-9/10"));
}

#[test]
fn a_range_outside_the_file_gives_416() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=10-20"));
    assert_eq!(reply.status, 416);
    assert_eq!(reply.header("content-range"), Some("bytes */10"));
    assert!(reply.body.is_none());
}

#[test]
fn a_zero_suffix_gives_416() {
    assert_eq!(
        ByteRange::choose(Some("bytes=-0"), 10),
        RangeChoice::Outside
    );
}

#[test]
fn several_ranges_give_the_full_file() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &ranged("bytes=0-1,4-5"));
    assert_eq!(reply.status, 200);
    assert_eq!(all_bytes(reply), TEXT);
}

#[test]
fn broken_ranges_give_the_full_file() {
    assert_eq!(ByteRange::choose(Some("bytes=5-2"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(Some("bytes=-"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(Some("bytes=a-b"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(Some("items=0-1"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(Some("bytes=+1-2"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(Some("bytes"), 10), RangeChoice::Full);
    assert_eq!(ByteRange::choose(None, 10), RangeChoice::Full);
}

#[test]
fn a_matching_if_none_match_gives_304() {
    let folder = folder();
    let first = ask(folder.path(), "data.bin", &FileRequest::default());
    let etag = first.header("etag").expect("etag").to_owned();
    let request = FileRequest {
        if_none_match: Some(format!("\"other\", W/{etag}")),
        ..FileRequest::default()
    };
    let reply = ask(folder.path(), "data.bin", &request);
    assert_eq!(reply.status, 304);
    assert_eq!(reply.header("etag"), Some(etag.as_str()));
    assert!(reply.body.is_none());
}

#[test]
fn a_star_if_none_match_gives_304() {
    let folder = folder();
    let request = FileRequest {
        if_none_match: Some(String::from("*")),
        ..FileRequest::default()
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 304);
}

#[test]
fn a_different_if_none_match_wins_over_if_modified_since() {
    let folder = folder();
    let request = FileRequest {
        if_none_match: Some(String::from("\"other\"")),
        if_modified_since: Some(String::from("Fri, 31 Dec 9999 23:59:59 GMT")),
        ..FileRequest::default()
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 200);
}

#[test]
fn if_modified_since_after_the_change_gives_304() {
    let folder = folder();
    let first = ask(folder.path(), "data.bin", &FileRequest::default());
    let request = FileRequest {
        if_modified_since: first.header("last-modified").map(str::to_owned),
        ..FileRequest::default()
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 304);
}

#[test]
fn if_modified_since_before_the_change_gives_200() {
    let folder = folder();
    let request = FileRequest {
        if_modified_since: Some(String::from("Thu, 01 Jan 1970 00:00:00 GMT")),
        ..FileRequest::default()
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 200);
}

#[test]
fn a_broken_if_modified_since_is_ignored() {
    let folder = folder();
    let request = FileRequest {
        if_modified_since: Some(String::from("yesterday")),
        ..FileRequest::default()
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 200);
}

#[test]
fn if_range_with_the_current_etag_keeps_the_range() {
    let folder = folder();
    let first = ask(folder.path(), "data.bin", &FileRequest::default());
    let request = FileRequest {
        if_range: first.header("etag").map(str::to_owned),
        ..ranged("bytes=0-1")
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 206);
}

#[test]
fn if_range_with_the_current_date_keeps_the_range() {
    let folder = folder();
    let first = ask(folder.path(), "data.bin", &FileRequest::default());
    let request = FileRequest {
        if_range: first.header("last-modified").map(str::to_owned),
        ..ranged("bytes=0-1")
    };
    assert_eq!(ask(folder.path(), "data.bin", &request).status, 206);
}

#[test]
fn if_range_with_an_old_etag_sends_the_full_file() {
    let folder = folder();
    let request = FileRequest {
        if_range: Some(String::from("\"old\"")),
        ..ranged("bytes=0-1")
    };
    let reply = ask(folder.path(), "data.bin", &request);
    assert_eq!(reply.status, 200);
    assert_eq!(all_bytes(reply), TEXT);
}

#[test]
fn the_etag_changes_with_size_and_time() {
    let first = Validators::from_parts(10, Duration::from_secs(5));
    assert_ne!(
        first.etag,
        Validators::from_parts(11, Duration::from_secs(5)).etag
    );
    assert_ne!(
        first.etag,
        Validators::from_parts(10, Duration::from_millis(5001)).etag
    );
    assert_eq!(first.last_modified, "Thu, 01 Jan 1970 00:00:05 GMT");
}

#[test]
fn head_gives_the_same_headers_without_a_body() {
    let folder = folder();
    let get = ask(folder.path(), "data.bin", &FileRequest::default());
    let head = ask(
        folder.path(),
        "data.bin",
        &FileRequest {
            head: true,
            ..FileRequest::default()
        },
    );
    assert_eq!(head.status, 200);
    assert_eq!(head.headers, get.headers);
    assert_eq!(head.header("content-length"), Some("10"));
    assert!(head.body.is_none());
}

#[test]
fn head_with_a_range_gives_206_without_a_body() {
    let folder = folder();
    let request = FileRequest {
        head: true,
        ..ranged("bytes=2-3")
    };
    let reply = ask(folder.path(), "data.bin", &request);
    assert_eq!(reply.status, 206);
    assert_eq!(reply.header("content-length"), Some("2"));
    assert!(reply.body.is_none());
}

#[test]
fn an_empty_file_gives_200_with_no_bytes() {
    let folder = folder();
    let reply = ask(folder.path(), "empty.bin", &FileRequest::default());
    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("content-length"), Some("0"));
    assert!(all_bytes(reply).is_empty());
}

#[test]
fn any_range_of_an_empty_file_gives_416() {
    let folder = folder();
    assert_eq!(
        ask(folder.path(), "empty.bin", &ranged("bytes=0-")).status,
        416
    );
    assert_eq!(
        ask(folder.path(), "empty.bin", &ranged("bytes=-1")).status,
        416
    );
}

#[test]
fn a_file_that_gets_shorter_ends_with_an_error() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &FileRequest::default());
    fs::write(folder.path().join("data.bin"), b"0123").expect("shorten");
    let mut body = reply.body.expect("body");
    assert_eq!(body.read_piece().expect("piece").expect("bytes"), b"0123");
    let error = body.read_piece().expect_err("error");
    assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
}

#[test]
fn a_big_file_is_read_in_pieces_of_64_kib() {
    let folder = folder();
    fs::write(folder.path().join("big.bin"), vec![7; 150_000]).expect("write");
    let reply = ask(folder.path(), "big.bin", &FileRequest::default());
    let mut body = reply.body.expect("body");
    assert_eq!(
        body.read_piece().expect("piece").expect("bytes").len(),
        65_536
    );
    assert_eq!(body.remaining(), 150_000 - 65_536);
}

#[test]
fn every_answer_gets_the_safety_headers() {
    let folder = folder();
    let reply = ask(folder.path(), "data.bin", &FileRequest::default());
    assert_eq!(
        reply.header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    assert!(reply.header("content-security-policy").is_none());
    assert!(
        reply
            .header("content-disposition")
            .expect("disposition")
            .starts_with("attachment;")
    );
}

#[test]
fn html_and_svg_get_a_sandbox_policy() {
    let folder = folder();
    let reply = ask(folder.path(), "inner/page.html", &FileRequest::default());
    assert_eq!(
        reply.header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(reply.header("content-security-policy"), Some("sandbox"));
    let svg = passive("logo.SVG");
    assert!(svg.contains(&(
        String::from("content-security-policy"),
        String::from("sandbox")
    )));
}

#[test]
fn an_inline_root_answers_inline() {
    let headers = SafetyHeaders::for_file(
        "photo.jpg",
        true,
        &ContentKind::choose("photo.jpg", None, false),
    );
    let disposition = &headers
        .iter()
        .find(|(name, _)| name == "content-disposition")
        .expect("disposition")
        .1;
    assert!(disposition.starts_with("inline;"), "{disposition}");
}

#[test]
fn an_attachment_name_with_quotes_is_made_safe() {
    let headers = passive("a\"b\\c.txt");
    let disposition = &headers[4].1;
    assert_eq!(
        disposition,
        "attachment; filename=\"a_b_c.txt\"; filename*=UTF-8''a%22b%5Cc.txt"
    );
}

#[test]
fn an_attachment_name_in_other_scripts_is_encoded() {
    let headers = passive("dir/résumé 日本.pdf");
    let disposition = &headers[4].1;
    assert_eq!(
        disposition,
        "attachment; filename=\"r_sum____.pdf\"; filename*=UTF-8''r%C3%A9sum%C3%A9%20%E6%97%A5%E6%9C%AC.pdf"
    );
}

#[test]
fn request_headers_are_read_without_case() {
    let headers = vec![
        (String::from("Range"), String::from(" bytes=0-1 ")),
        (String::from("IF-NONE-MATCH"), String::from("\"x\"")),
        (String::from("If-Modified-Since"), String::from("d")),
        (String::from("if-range"), String::from("\"y\"")),
    ];
    let request = FileRequest::from_headers(true, &headers);
    assert!(request.head);
    assert_eq!(request.range.as_deref(), Some("bytes=0-1"));
    assert_eq!(request.if_none_match.as_deref(), Some("\"x\""));
    assert_eq!(request.if_modified_since.as_deref(), Some("d"));
    assert_eq!(request.if_range.as_deref(), Some("\"y\""));
}

#[test]
fn a_refusal_is_a_404() {
    assert_eq!(FileRefusal::STATUS, 404);
}

#[cfg(unix)]
#[test]
fn a_fixed_root_reached_through_a_link_is_still_served() {
    let folder = folder();
    let links = tempfile::tempdir().expect("links");
    let link = links.path().join("media");
    std::os::unix::fs::symlink(folder.path(), &link).expect("link");
    let reply = FileAnswer::prepare(&root(&link), "data.bin", &FileRequest::default());
    assert_eq!(reply.expect("reply").status, 200);
}

#[cfg(unix)]
#[test]
fn a_mountlater_root_that_is_a_link_is_refused() {
    let folder = folder();
    let links = tempfile::tempdir().expect("links");
    let link = links.path().join("drive");
    std::os::unix::fs::symlink(folder.path(), &link).expect("link");
    let later = FileRoot {
        folder: link,
        inline: false,
        mount_later: true,
        active_types: false,
    };
    let refusal = FileAnswer::prepare(&later, "data.bin", &FileRequest::default())
        .err()
        .expect("refused");
    assert!(refusal.reason.contains("link"), "{}", refusal.reason);
}

#[test]
fn windows_name_rules_do_not_apply_on_other_systems() {
    for name in [
        "10:30 notes.txt",
        "data.bin:stream",
        "C:data.bin",
        "data.",
        "data ",
        "inner/con.txt",
        "NUL",
        "lpt9.log",
    ] {
        assert!(elsewhere(name).is_ok(), "{name}");
        assert!(windows(name).is_err(), "{name}");
    }
}

#[test]
fn root_protection_holds_on_every_system() {
    for name in [
        "..",
        "inner/../data.bin",
        "inner/..",
        "./data.bin",
        "inner//page.html",
        "/etc/passwd",
        "//server/share/data.bin",
        "\\Windows\\win.ini",
        "inner\\..\\data.bin",
        "data\0.bin",
        "data\n.bin",
        "data\u{7f}.bin",
        "",
    ] {
        assert!(elsewhere(name).is_err(), "{name:?}");
        assert!(windows(name).is_err(), "{name:?}");
    }
}

#[cfg(unix)]
#[test]
fn names_that_only_windows_refuses_are_served_here() {
    let folder = folder();
    for name in [
        "10:30 notes.txt",
        "data.",
        "data ",
        "con.txt",
        "inner/nul.log",
    ] {
        fs::write(folder.path().join(name), TEXT).expect("write");
        let reply = ask(folder.path(), name, &FileRequest::default());
        assert_eq!(reply.status, 200, "{name}");
        assert_eq!(all_bytes(reply), TEXT, "{name}");
    }
}

#[test]
fn a_passive_file_names_its_type_and_answers_inline_on_an_inline_root() {
    let folder = folder();
    fs::write(folder.path().join("a.PDF"), TEXT).expect("write");
    let root = shaped(folder.path(), true, false);
    let reply = FileAnswer::prepare(&root, "a.PDF", &FileRequest::default()).expect("reply");
    assert_eq!(reply.header("content-type"), Some("application/pdf"));
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    assert!(
        reply
            .header("content-disposition")
            .expect("disposition")
            .starts_with("inline;")
    );
}

#[test]
fn common_passive_endings_get_their_types() {
    for (name, value) in [
        ("a.png", "image/png"),
        ("a.jpg", "image/jpeg"),
        ("a.jpeg", "image/jpeg"),
        ("a.gif", "image/gif"),
        ("a.webp", "image/webp"),
        ("a.avif", "image/avif"),
        ("a.txt", "text/plain; charset=utf-8"),
        ("a.json", "text/plain; charset=utf-8"),
        ("a.csv", "text/csv; charset=utf-8"),
        ("a.mp4", "video/mp4"),
        ("a.mov", "video/quicktime"),
        ("a.webm", "video/webm"),
        ("a.mp3", "audio/mpeg"),
        ("a.m4a", "audio/mp4"),
        ("a.wav", "audio/wav"),
        ("a.flac", "audio/flac"),
        ("a.ogg", "audio/ogg"),
    ] {
        let kind = ContentKind::choose(name, None, false);
        assert_eq!(kind.value, value, "{name}");
        assert!(kind.known, "{name}");
    }
}

#[test]
fn active_and_unknown_files_are_attachments_even_on_an_inline_root() {
    let folder = folder();
    let root = shaped(folder.path(), true, false);
    for name in ["inner/page.html", "data.bin"] {
        let reply = FileAnswer::prepare(&root, name, &FileRequest::default()).expect("reply");
        assert_eq!(
            reply.header("content-type"),
            Some("application/octet-stream"),
            "{name}"
        );
        assert!(
            reply
                .header("content-disposition")
                .expect("disposition")
                .starts_with("attachment;"),
            "{name}"
        );
    }
    for name in [
        "a.htm", "a.xhtml", "a.svg", "a.xml", "a.js", "a.mjs", "a.css", "a.wasm", "a",
    ] {
        let kind = ContentKind::choose(name, None, false);
        assert_eq!(kind.value, "application/octet-stream", "{name}");
        assert!(!kind.known, "{name}");
    }
}

#[test]
fn a_root_with_active_types_sends_a_page_with_its_type_and_the_sandbox() {
    let folder = folder();
    let root = shaped(folder.path(), true, true);
    let reply =
        FileAnswer::prepare(&root, "inner/page.html", &FileRequest::default()).expect("reply");
    assert_eq!(
        reply.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(reply.header("content-security-policy"), Some("sandbox"));
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
}

#[test]
fn a_handler_may_choose_only_a_passive_type_by_default() {
    let chosen =
        |handler: &str, active: bool| ContentKind::choose("data.bin", Some(handler), active).value;
    assert_eq!(chosen("image/png", false), "image/png");
    assert_eq!(chosen("Application/PDF; name=x", false), "application/pdf");
    assert_eq!(chosen("text/html", false), "application/octet-stream");
    assert_eq!(chosen("image/svg+xml", false), "application/octet-stream");
    assert_eq!(
        chosen("application/json", false),
        "application/octet-stream"
    );
    assert_eq!(chosen("text/html", true), "text/html; charset=utf-8");
    assert_eq!(
        ContentKind::choose("a.pdf", Some("text/html"), false).value,
        "application/pdf"
    );
}

#[test]
fn a_range_and_head_keep_the_type() {
    let folder = folder();
    fs::write(folder.path().join("a.mp4"), TEXT).expect("write");
    let part = ask(folder.path(), "a.mp4", &ranged("bytes=2-5"));
    assert_eq!(part.status, 206);
    assert_eq!(part.header("content-type"), Some("video/mp4"));
    let head = FileRequest {
        head: true,
        ..FileRequest::default()
    };
    let reply = ask(folder.path(), "a.mp4", &head);
    assert_eq!(reply.header("content-type"), Some("video/mp4"));
    assert!(reply.header("etag").is_some());
    assert!(reply.header("last-modified").is_some());
    assert!(reply.body.is_none());
}
