use crate::app::TestApp;
use serde_json::{Value, json};
use std::fs::{File, FileTimes};
use std::path::Path;
use std::time::{Duration, SystemTime};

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
async fn registry_check_is_queued_each_time_the_candle_root_is_marked_changed() {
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
    settled(&app, 3).await;
    app.stop().await;
}
