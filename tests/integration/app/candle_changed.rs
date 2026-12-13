use crate::app::TestApp;
use serde_json::{Value, json};
use std::fs::{File, FileTimes};
use std::path::Path;
use std::time::{Duration, SystemTime};
use time::OffsetDateTime;
use time::macros::datetime;

const CHANGED: &str = "candles.changed.json";

async fn registry_checks(app: &TestApp) -> Vec<(Value, String)> {
    sqlx::query_as(
        "select target, status from jobs where kind = 'registry_check' order by created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn settled(app: &TestApp, count: usize) -> Vec<(Value, String)> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let checks = registry_checks(app).await;
        if checks.len() == count && checks.iter().all(|(_, status)| status == "done") {
            return checks;
        }
        assert!(tokio::time::Instant::now() < deadline, "{checks:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn mark(root: &Path, at: SystemTime) {
    let file = root.join(CHANGED);
    std::fs::write(&file, b"{}").unwrap();
    let opened = File::options().write(true).open(&file).unwrap();
    opened.set_times(FileTimes::new().set_modified(at)).unwrap();
}

#[tokio::test]
async fn a_marked_change_queues_registry_check_at_most_once_a_date() {
    let archive = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(archive.path().join("INDICES/NIFTY")).unwrap();
    let candles = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(candles.path().join("1MIN")).unwrap();
    let first = SystemTime::UNIX_EPOCH + Duration::from_secs(1_790_000_000);
    mark(candles.path(), first);
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", candles.path().to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    let checks = settled(&app, 1).await;
    assert_eq!(checks[0].0, json!({}));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 1);
    mark(candles.path(), first + Duration::from_secs(60));
    let checks = settled(&app, 2).await;
    let date = checks[1].0["after_candles"].as_str().unwrap();
    assert_eq!(date.len(), "2026-12-13".len(), "{checks:?}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 2);
    std::fs::remove_file(candles.path().join(CHANGED)).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 2);
    mark(candles.path(), first + Duration::from_secs(120));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 2);
    app.clock.advance(time::Duration::days(1));
    let checks = settled(&app, 3).await;
    assert_eq!(checks[2].0, json!({ "after_candles": "2026-11-01" }));
    app.stop().await;
}

fn day_file(root: &Path, relative: &str, at: OffsetDateTime) {
    let file = root.join(relative);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"candles").unwrap();
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(at.unix_timestamp() as u64);
    let opened = File::options().write(true).open(&file).unwrap();
    opened
        .set_times(FileTimes::new().set_modified(modified))
        .unwrap();
}

#[tokio::test]
async fn after_the_close_a_day_file_newer_than_the_last_registration_queues_one_check() {
    let archive = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(archive.path().join("INDICES/NIFTY")).unwrap();
    let candles = tempfile::tempdir().unwrap();
    let morning = datetime!(2026-10-30 11:00:00 +05:30);
    let root = candles.path();
    day_file(
        root,
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        morning - time::Duration::days(1),
    );
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", root.to_str()),
    ];
    let app = TestApp::start_at(morning, &changes).await;
    let checks = settled(&app, 1).await;
    assert_eq!(checks[0].0, json!({}));
    day_file(
        root,
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-30.bin.zst",
        morning + time::Duration::minutes(30),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        registry_checks(&app).await.len(),
        1,
        "no scan while the session is open"
    );
    app.clock.advance(time::Duration::hours(7));
    let checks = settled(&app, 2).await;
    assert_eq!(checks[1].0, json!({ "after_candles": "2026-10-30" }));
    let evening = morning + time::Duration::hours(7);
    day_file(
        root,
        "1MIN/INDEX/NSE/BANKNIFTY/2026/2026-10-30.bin.zst",
        evening + time::Duration::minutes(30),
    );
    app.clock.advance(time::Duration::hours(1));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        registry_checks(&app).await.len(),
        2,
        "the root is scanned once a date"
    );
    app.stop().await;
}

#[tokio::test]
async fn after_the_close_nothing_newer_than_the_last_registration_queues_nothing() {
    let archive = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(archive.path().join("INDICES/NIFTY")).unwrap();
    let candles = tempfile::tempdir().unwrap();
    let morning = datetime!(2026-10-30 11:00:00 +05:30);
    let root = candles.path();
    day_file(
        root,
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        morning - time::Duration::days(1),
    );
    day_file(
        root,
        "_state/limits.json",
        morning + time::Duration::hours(1),
    );
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", root.to_str()),
    ];
    let app = TestApp::start_at(morning, &changes).await;
    settled(&app, 1).await;
    app.clock.advance(time::Duration::hours(7));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(registry_checks(&app).await.len(), 1);
    app.stop().await;
}
