use crate::app::TestApp;
use crate::builder::{ended, examples, queued};
use crate::isolation::caller_of;
use ssp_app::jobs::builder::run_folder;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);
const LEFT: &[u8] = b"renamed before the crash, never marked done";

#[tokio::test]
async fn a_run_retried_after_a_crash_past_its_rename_is_run_again_and_completes() {
    let root = examples();
    let changes = [("SSP_ARCHIVE_DIR", Some(root.to_str().unwrap()))];
    let app = TestApp::start_held(FRIDAY_10, &changes).await;
    let admin = app.admin().await;
    let (_, run) = queued(&app, &admin).await;
    let admin_id = caller_of(&app, "admin").await.id;
    let folder = run_folder(app.data_path(), admin_id, run);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("fills.parquet"), LEFT).unwrap();
    app.clock.advance(Duration::hours(6));
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    assert_ne!(std::fs::read(folder.join("fills.parquet")).unwrap(), LEFT);
    assert!(folder.join("run.json").is_file());
    app.stop().await;
}
