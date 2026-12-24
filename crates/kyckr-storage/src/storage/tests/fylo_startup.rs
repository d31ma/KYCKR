use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{ManagedStorage, fylo_is_available, fylo_url};

struct PausedFylo;

impl PausedFylo {
    const PAUSE: Duration = Duration::from_millis(1_500);

    fn process_id(root: &Path) -> String {
        let output = Command::new("pgrep")
            .arg("-f")
            .arg(format!(
                "({}) exec --loop --root {}",
                crate::StorageProgram::NAMES.join("|"),
                root.display()
            ))
            .output()
            .expect("pgrep");
        let ids = String::from_utf8_lossy(&output.stdout);
        ids.lines()
            .next()
            .expect("one byckr process for the root")
            .trim()
            .to_owned()
    }

    fn signal(process_id: &str, signal: &str) -> bool {
        Command::new("kill")
            .args([signal, process_id])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn pause_for_a_while(process_id: &str) -> JoinHandle<bool> {
        Self::pause_for(process_id, Self::PAUSE)
    }

    fn pause_for(process_id: &str, pause: Duration) -> JoinHandle<bool> {
        assert!(Self::signal(process_id, "-STOP"), "pause byckr");
        let process_id = process_id.to_owned();
        std::thread::spawn(move || {
            std::thread::sleep(pause);
            Self::signal(&process_id, "-CONT")
        })
    }
}

fn fylo_runs_here() -> bool {
    let available = fylo_is_available();
    assert!(
        available || !crate::storage::test_requirements::TestRequirements::storage(),
        "byckr binary is required on this runner"
    );
    available
}

fn canonical_root(directory: &tempfile::TempDir) -> PathBuf {
    std::fs::canonicalize(directory.path()).expect("canonical root")
}

struct StoreBudget;

impl StoreBudget {
    const NORMAL_MS: u64 = 1_000;
    const WRITE_DURING_CLOSE_MS: u64 = 3_000;
    const CLOSE_GRACE: Duration = Duration::from_secs(2);
}

async fn store_with_timeout(root: &Path, milliseconds: u64) -> ManagedStorage {
    let datasource = json!({"driver": "byckr", "url": fylo_url(root), "timeout": milliseconds});
    ManagedStorage::connect_with_deadline_factor(&json!({"yon": {"datasource": datasource}}), 1)
        .await
        .expect("store")
}

fn document(command: &str, extra: &Value) -> Value {
    let mut document =
        json!({"operation": "document", "command": command, "collection": "hd-events"});
    for (key, value) in extra.as_object().expect("extra fields") {
        document[key] = value.clone();
    }
    document
}

#[tokio::test]
async fn a_first_request_slower_than_the_deadline_finishes_and_the_same_fylo_stays() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    let first = PausedFylo::process_id(&root);
    let resumed = PausedFylo::pause_for_a_while(&first);
    let started = Instant::now();
    let created = store
        .execute(&document("createCollection", &json!({})))
        .await;
    let took = started.elapsed();
    assert!(resumed.join().expect("resume thread"), "resume byckr");
    created.expect("the first request after a start gets the start-up deadline");
    assert!(took >= Duration::from_millis(1_400), "{took:?}");
    for count in 0..3 {
        let insert = document("insert", &json!({"value": {"n": count}}));
        store.execute(&insert).await.expect("later calls answer");
    }
    assert_eq!(
        PausedFylo::process_id(&root),
        first,
        "the slow byckr was not stopped and started again"
    );
    store.close().await;
}

#[tokio::test]
async fn a_later_request_to_the_same_collection_keeps_the_normal_deadline() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    store
        .execute(&document("createCollection", &json!({})))
        .await
        .expect("collection");
    let fylo = PausedFylo::process_id(&root);
    let resumed = PausedFylo::pause_for_a_while(&fylo);
    let started = Instant::now();
    let failure = store
        .execute(&document("insert", &json!({"value": {"n": 1}})))
        .await
        .expect_err("a request that is not the first passes its deadline")
        .to_string();
    let took = started.elapsed();
    assert!(resumed.join().expect("resume thread"), "resume byckr");
    assert!(
        failure.contains("deadline exceeded during BYCKR putData"),
        "{failure}"
    );
    assert!(took < Duration::from_millis(1_400), "{took:?}");
    let exists = store
        .execute(&document("collectionExists", &json!({})))
        .await;
    assert_eq!(exists.expect("the next call answers"), json!(true));
    store.close().await;
}

async fn insert_then_close(store: &ManagedStorage) -> (Result<Value, crate::Failure>, Duration) {
    let insert = document("insert", &json!({"value": {"n": 1}}));
    let close_soon = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let started = Instant::now();
        store.close().await;
        started.elapsed()
    };
    tokio::join!(store.execute(&insert), close_soon)
}

async fn stored_documents(root: &Path) -> usize {
    let reader = store_with_timeout(root, StoreBudget::NORMAL_MS).await;
    let find = json!({"operation": "document", "command": "scroll", "collection": "hd-events", "size": 100});
    let answer = reader.execute(&find).await.expect("scroll");
    reader.close().await;
    answer["content"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn closing_the_store_stops_an_idle_fylo_at_once() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    store
        .execute(&document("createCollection", &json!({})))
        .await
        .expect("collection");
    let fylo = PausedFylo::process_id(&root);
    let started = Instant::now();
    store.close().await;
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "{:?}",
        started.elapsed()
    );
    assert!(!PausedFylo::signal(&fylo, "-0"), "byckr has exited");
}

#[tokio::test]
async fn closing_the_store_during_a_write_lets_the_write_finish() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::WRITE_DURING_CLOSE_MS).await;
    store
        .execute(&document("createCollection", &json!({})))
        .await
        .expect("collection");
    let fylo = PausedFylo::process_id(&root);
    let resumed = PausedFylo::pause_for(&fylo, Duration::from_millis(400));
    let (inserted, closing) = insert_then_close(&store).await;
    assert!(resumed.join().expect("resume thread"), "resume byckr");
    inserted.expect("the write in progress answers");
    assert!(closing < StoreBudget::CLOSE_GRACE, "{closing:?}");
    assert_eq!(stored_documents(&root).await, 1);
}

#[tokio::test]
async fn closing_the_store_waits_for_a_stuck_fylo_only_a_short_time() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    store
        .execute(&document("createCollection", &json!({})))
        .await
        .expect("collection");
    let fylo = PausedFylo::process_id(&root);
    assert!(PausedFylo::signal(&fylo, "-STOP"), "pause byckr");
    let (_inserted, closing) = insert_then_close(&store).await;
    PausedFylo::signal(&fylo, "-KILL");
    assert!(closing < Duration::from_millis(2_500), "{closing:?}");
}

#[tokio::test]
async fn a_first_write_to_a_second_collection_after_a_start_gets_the_allowance() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let setup = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    for name in ["people", "local-parts"] {
        let create =
            json!({"operation": "document", "command": "createCollection", "collection": name});
        setup.execute(&create).await.expect("collection");
    }
    setup.close().await;
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    let person = json!({"operation": "document", "command": "insert", "collection": "people", "value": {"name": "a"}});
    store.execute(&person).await.expect("first write");
    let fylo = PausedFylo::process_id(&root);
    let resumed = PausedFylo::pause_for_a_while(&fylo);
    let started = Instant::now();
    let part = json!({"operation": "document", "command": "insert", "collection": "local-parts", "value": {"part": "a"}});
    let written = store.execute(&part).await;
    let took = started.elapsed();
    assert!(resumed.join().expect("resume thread"), "resume byckr");
    written.expect("the first write to the second collection gets the start-up allowance");
    assert!(took >= Duration::from_millis(1_400), "{took:?}");
    store.close().await;
}

#[tokio::test]
async fn a_call_with_almost_no_time_left_is_not_sent_and_fylo_stays() {
    if !fylo_runs_here() {
        return;
    }
    let directory = tempfile::tempdir().expect("root");
    let root = canonical_root(&directory);
    let store = store_with_timeout(&root, StoreBudget::NORMAL_MS).await;
    let exists = document("collectionExists", &json!({}));
    store
        .execute(&document("createCollection", &json!({})))
        .await
        .expect("collection");
    let fylo = PausedFylo::process_id(&root);
    let almost_spent = Instant::now() + Duration::from_millis(50);
    let failure = store
        .execute_within(&exists, Some(almost_spent))
        .await
        .expect_err("less than 100 ms is left")
        .to_string();
    assert!(
        failure.contains("before the BYCKR request was sent; the store-time budget is spent and nothing was written"),
        "{failure}"
    );
    assert_eq!(
        store.execute(&exists).await.expect("the next call"),
        json!(true)
    );
    assert_eq!(
        PausedFylo::process_id(&root),
        fylo,
        "the same byckr keeps running"
    );
    store.close().await;
}
