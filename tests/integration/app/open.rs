use crate::app::TestApp;
use crate::builder::{copied, ended, examples, queued, registry_checks_done};
use crate::isolation::caller_of;
use ssp_app::jobs::builder::run_folder;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const BEFORE_THE_OPEN: OffsetDateTime = datetime!(2026-10-30 09:14:30 +05:30);
const FIRST_DAY: &str = "INDICES/NIFTY/2026-10-26.bin.zst";

pub fn fifo_at(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success(), "mkfifo {}", path.display());
}

async fn opened_by_the_run(path: &Path) -> File {
    let at = path.to_path_buf();
    let opening = tokio::task::spawn_blocking(move || OpenOptions::new().write(true).open(at));
    match tokio::time::timeout(Wait::from_secs(30), opening).await {
        Ok(opened) => opened.unwrap().unwrap(),
        Err(_) => {
            let _release = File::open(path);
            panic!("the run never opened {}", path.display());
        }
    }
}

async fn job_of(app: &TestApp, run: Uuid) -> (String, Option<String>, i32, i32) {
    sqlx::query_as(
        "select status, last_reason, attempts, requeues from jobs where kind = 'builder_run' \
         and target->>'run_id' = $1",
    )
    .bind(run.to_string())
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn run_status(app: &TestApp, run: Uuid) -> String {
    sqlx::query_scalar("select status from runs where id = $1")
        .bind(run)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    while !done().await {
        assert!(tokio::time::Instant::now() < deadline, "{what}");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

#[tokio::test]
async fn with_the_hold_on_a_run_running_at_the_open_stops_leaves_no_output_and_runs_after_the_close()
 {
    let archive = tempfile::tempdir().unwrap();
    copied(&examples(), archive.path());
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_held(BEFORE_THE_OPEN, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    until("no registry_check at start", async || {
        registry_checks_done(&app).await > 0
    })
    .await;
    let day = archive.path().join(FIRST_DAY);
    let bytes = std::fs::read(&day).unwrap();
    std::fs::remove_file(&day).unwrap();
    fifo_at(&day);
    let (_, run) = queued(&app, &admin).await;
    let mut held = opened_by_the_run(&day).await;
    std::fs::remove_file(&day).unwrap();
    std::fs::write(&day, &bytes).unwrap();
    app.clock.advance(Duration::seconds(30));
    until("the run was not queued again at the open", async || {
        job_of(&app, run).await.0 == "queued"
    })
    .await;
    let requeued = job_of(&app, run).await;
    let reason = Some("requeued_at_open".to_string());
    assert_eq!(requeued, ("queued".to_string(), reason, 0, 1));
    assert_eq!(run_status(&app, run).await, "queued");
    let fed = tokio::task::spawn_blocking(move || {
        let _ = held.write_all(&bytes);
    });
    fed.await.unwrap();
    let admin_id = caller_of(&app, "admin").await.id;
    let folder = run_folder(app.data_path(), admin_id, run);
    let partial = folder.with_file_name(format!(".{run}.partial"));
    until(
        "the run's partial output stayed after the open",
        async || !partial.exists(),
    )
    .await;
    assert!(!folder.exists(), "the run finished after the open");
    app.clock
        .advance(Duration::hours(6) + Duration::minutes(26));
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let (status, _, attempts, requeues) = job_of(&app, run).await;
    assert_eq!((status.as_str(), attempts, requeues), ("done", 0, 1));
    assert!(folder.exists(), "the run kept no folder after the close");
    app.stop().await;
}
