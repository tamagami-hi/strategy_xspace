use crate::app::{Auth, TestApp};
use crate::archive::write_day;
use crate::isolation::caller_of;
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy::{create, example_a};
use aws_lc_rs::digest::{SHA256, digest};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::metrics::report::{METRICS_FILE, Metrics};
use ssp_core::results::json::read_json;
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

fn hashed_seed(text: &str) -> u64 {
    let hashed = digest(&SHA256, text.as_bytes());
    u64::from_be_bytes(hashed.as_ref()[..8].try_into().unwrap())
}

pub fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
}

pub fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copied(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub async fn start(at: OffsetDateTime, archive: &Path) -> TestApp {
    let root = archive.to_str().unwrap();
    TestApp::start_at(at, &[("SSP_ARCHIVE_DIR", Some(root))]).await
}

async fn posted(app: &TestApp, auth: &Auth, strategy: Uuid) -> Uuid {
    let body = run_body(strategy, "2026-10-26", "2026-10-28");
    let reply = post_run(app, auth, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    reply.body["run_id"].as_str().unwrap().parse().unwrap()
}

pub async fn queued(app: &TestApp, auth: &Auth) -> (Uuid, Uuid) {
    let created = create(app, auth, "example A", example_a()).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    (strategy, posted(app, auth, strategy).await)
}

pub async fn ended(app: &TestApp, run: Uuid) -> (String, Option<String>) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(30);
    loop {
        let found: (String, Option<String>) =
            sqlx::query_as("select status, error from runs where id = $1")
                .bind(run)
                .fetch_one(&app.pool)
                .await
                .unwrap();
        if ["done", "failed", "cancelled"].contains(&found.0.as_str()) {
            return found;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the run is still {}",
            found.0
        );
        tokio::time::sleep(Wait::from_millis(50)).await;
    }
}

async fn job_of(app: &TestApp, run: Uuid) -> (String, Option<String>, Option<Value>) {
    sqlx::query_as(
        "select status, last_reason, progress from jobs where kind = 'builder_run' \
         and target->>'run_id' = $1",
    )
    .bind(run.to_string())
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_run_ends_done_with_its_folder_its_trial_and_its_analysis_queued() {
    let app = start(crate::app::START, &examples()).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let (_, run) = queued(&app, &ann).await;
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let ann_id = caller_of(&app, "ann").await.id;
    let folder = run_folder(app.data_path(), ann_id, run);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    let metrics: Metrics = read_json(&folder.join(METRICS_FILE)).unwrap();
    let partial = folder.with_file_name(format!(".{run}.partial"));
    assert!(!partial.exists());
    let stored: (Option<i32>, Option<i32>, Option<Value>, Option<i64>, bool) = sqlx::query_as(
        "select days_total, days_done, metrics, results_bytes, started_at is not null \
         from runs where id = $1",
    )
    .bind(run)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let days = record.days_total as i32;
    assert_eq!((stored.0, stored.1), (Some(days), Some(days)));
    assert_eq!(stored.2, Some(serde_json::to_value(&metrics).unwrap()));
    assert!(stored.3.is_some_and(|bytes| bytes > 0));
    assert!(stored.4, "the run was never marked running");
    let (status, _, progress) = job_of(&app, run).await;
    assert_eq!(status, "done");
    let summary = progress.unwrap();
    assert_eq!(summary["folder"], format!("users/{ann_id}/runs/{run}"));
    assert_eq!(summary["days_traded"], record.days_traded);
    let lot: i64 = sqlx::query_scalar(
        "select id from lot_sizes where underlying = 'NIFTY' \
         and instrument_kind = 'index_option' and first_expiry = '2026-01-06'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        summary["lot_size_rows"],
        json!([{"id": lot, "underlying": "NIFTY", "instrument_kind": "index_option",
                "lot_size": 65, "first_expiry": "2026-01-06", "verified": false}])
    );
    let analysis: (Uuid, String, bool, String, String, String) = sqlx::query_as(
        "select id, kind, automatic, seed::text, status, output_path from analyses \
         where $1 = any(subject_ids)",
    )
    .bind(run)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let base = format!("users/{ann_id}/runs/{run}/analysis/base");
    let want = (
        "full".to_string(),
        true,
        hashed_seed(&format!("{run}/base/full")).to_string(),
        "queued".to_string(),
        base.clone(),
    );
    assert_eq!(
        (analysis.1, analysis.2, analysis.3, analysis.4, analysis.5),
        want
    );
    let analysis_job: (Value, String, Option<Uuid>) =
        sqlx::query_as("select target, status, owner_id from jobs where kind = 'analysis'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        analysis_job,
        (
            json!({ "analysis_id": analysis.0 }),
            "queued".to_string(),
            Some(ann_id)
        )
    );
    let trial: (String, String) =
        sqlx::query_as("select source, daily_path from trial_ledger where run_id = $1")
            .bind(run)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let daily = format!("{base}/view/daily.parquet");
    assert_eq!(trial, ("run".to_string(), daily));
    let counted: i64 = sqlx::query_scalar("select trials_total from family_trial_counts")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(counted, 1);
    let served = app
        .call(Method::GET, &format!("{RUNS}/{run}/metrics"), &ann, None)
        .await;
    assert_eq!(
        served.body["metrics"],
        serde_json::to_value(&metrics).unwrap()
    );
    app.stop().await;
}

#[tokio::test]
async fn a_run_over_a_day_not_yet_scanned_waits_for_a_market_scan() {
    let archive = tempfile::tempdir().unwrap();
    copied(&examples(), archive.path());
    let app = start(crate::app::START, archive.path()).await;
    let admin = app.admin().await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    while scans_done(&app).await == 0 {
        assert!(tokio::time::Instant::now() < deadline, "no market_scan");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    write_day(archive.path(), "NIFTY", "2026-10-27", "2026-10-27", &[]);
    app.clock.advance(Duration::seconds(1));
    let (_, run) = queued(&app, &admin).await;
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let (_, reason, _) = job_of(&app, run).await;
    assert_eq!(reason.as_deref(), Some("awaiting_scan"));
    let awaited: (String, Value) = sqlx::query_as(
        "select status, target from jobs where kind = 'market_scan' \
         and target ? 'for_run'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(awaited, ("done".to_string(), json!({ "for_run": run })));
    app.stop().await;
}

#[tokio::test]
async fn a_run_whose_scan_fails_goes_ahead_and_queues_no_other() {
    let archive = tempfile::tempdir().unwrap();
    copied(&examples(), archive.path());
    let app = start(crate::app::START, archive.path()).await;
    let admin = app.admin().await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    while scans_done(&app).await == 0 {
        assert!(tokio::time::Instant::now() < deadline, "no market_scan");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    write_day(archive.path(), "NIFTY", "2026-10-27", "2026-10-27", &[]);
    for statement in [
        "create function hold_scans() returns trigger language plpgsql as \
         $$ begin raise exception 'the scan records are held by this test'; end $$",
        "create trigger hold_scans before insert or update on source_days \
         for each row execute function hold_scans()",
    ] {
        sqlx::query(statement).execute(&app.pool).await.unwrap();
    }
    app.clock.advance(Duration::seconds(1));
    let (_, run) = queued(&app, &admin).await;
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let (_, reason, _) = job_of(&app, run).await;
    assert_eq!(reason.as_deref(), Some("awaiting_scan"));
    let awaited: Vec<(String, Option<String>)> = sqlx::query_as(
        "select status, error from jobs where kind = 'market_scan' and target ? 'for_run'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(awaited.len(), 1, "{awaited:?}");
    assert_eq!(awaited[0].0, "failed");
    let error = awaited[0].1.as_deref().unwrap_or_default();
    assert!(error.contains("held by this test"), "{error}");
    app.stop().await;
}

pub async fn scans_done(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from jobs where kind = 'market_scan' and status = 'done'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn with_the_hold_on_a_leftover_partial_folder_is_removed_and_a_refused_run_fails_with_the_reason()
 {
    let root = examples();
    let changes = [("SSP_ARCHIVE_DIR", Some(root.to_str().unwrap()))];
    let app = TestApp::start_held(FRIDAY_10, &changes).await;
    let admin = app.admin().await;
    let (strategy, run) = queued(&app, &admin).await;
    let admin_id = caller_of(&app, "admin").await.id;
    let folder = run_folder(app.data_path(), admin_id, run);
    let leftover = folder.with_file_name(format!(".{run}.partial"));
    std::fs::create_dir_all(&leftover).unwrap();
    std::fs::write(leftover.join("fills.parquet"), b"from a crash").unwrap();
    app.clock.advance(Duration::hours(6));
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    assert!(!leftover.exists());
    app.clock.advance(Duration::days(2) + Duration::hours(18));
    let refused = posted(&app, &admin, strategy).await;
    sqlx::query("delete from lot_sizes where underlying = 'NIFTY'")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    let check = ssp_app::jobs::queue::Kind::MarketScan;
    ssp_app::jobs::queue::enqueue(&mut connection, None, check, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    app.clock.advance(Duration::hours(6));
    let (status, error) = ended(&app, refused).await;
    assert_eq!(status, "failed");
    let error = error.unwrap();
    assert!(error.contains("lot size"), "{error}");
    let failed = folder.with_file_name(format!(".{refused}.partial"));
    assert!(!failed.exists());
    assert!(!folder.with_file_name(refused.to_string()).exists());
    app.stop().await;
}

#[tokio::test]
async fn a_run_with_a_brokerage_plan_charges_it_and_so_do_its_adjustments() {
    let app = start(crate::app::START, &examples()).await;
    let admin = app.admin().await;
    let plan = json!({"name": "flat 20", "instrument_kind": "index_option",
                      "per_order_paise": 2000, "effective_from": "2024-01-01"});
    let plans = "/api/v1/admin/brokerage-plans";
    let added = app.call(Method::POST, plans, &admin, Some(plan)).await;
    assert_eq!(added.status, 201, "{}", added.text);
    let plan_id = added.body["id"].as_i64().unwrap();
    let created = create(&app, &admin, "example A", example_a()).await;
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(strategy, "2026-10-26", "2026-10-28");
    body["brokerage_plan_id"] = json!(plan_id);
    let reply = post_run(&app, &admin, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let admin_id = caller_of(&app, "admin").await.id;
    let folder = run_folder(app.data_path(), admin_id, run);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    assert_eq!(record.brokerage_plan.as_deref(), Some("flat 20"));
    assert!(
        record.rows.brokerage.contains(&plan_id),
        "{:?}",
        record.rows
    );
    let metrics: Metrics = read_json(&folder.join(METRICS_FILE)).unwrap();
    let excluded = |labels: &Value| {
        let labels = labels.as_array().unwrap();
        labels.iter().any(|label| label == "excl. brokerage")
    };
    assert!(!excluded(&serde_json::to_value(&metrics.labels).unwrap()));
    let path = format!("{RUNS}/{run}/adjustments");
    let settings = json!({"settings": {"slippage_pct": "0.1"}});
    let adjusted = app.call(Method::POST, &path, &admin, Some(settings)).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    assert!(
        !excluded(&adjusted.body["metrics"]["labels"]),
        "{}",
        adjusted.text
    );
    app.stop().await;
}

#[tokio::test]
async fn an_edit_of_the_plan_after_the_run_leaves_its_adjustments_charged_as_it_was() {
    let app = start(crate::app::START, &examples()).await;
    let admin = app.admin().await;
    let plans = "/api/v1/admin/brokerage-plans";
    let row = |name: &str, paise: i64| {
        json!({"name": name, "instrument_kind": "index_option", "per_order_paise": paise,
               "effective_from": "2024-01-01"})
    };
    let added = app
        .call(Method::POST, plans, &admin, Some(row("flat 20", 2000)))
        .await;
    let plan_id = added.body["id"].as_i64().unwrap();
    let created = create(&app, &admin, "example A", example_a()).await;
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(strategy, "2026-10-26", "2026-10-28");
    body["brokerage_plan_id"] = json!(plan_id);
    let reply = post_run(&app, &admin, body).await;
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let admin_id = caller_of(&app, "admin").await.id;
    let folder = run_folder(app.data_path(), admin_id, run);
    let base: Metrics = read_json(&folder.join(METRICS_FILE)).unwrap();
    let base = serde_json::to_value(&base).unwrap();
    let edit = format!("{plans}/{plan_id}");
    let path = format!("{RUNS}/{run}/adjustments");
    for (edited, excluded) in [
        (row("flat 20", 9000), "2026-01-01"),
        (row("flat 90", 9000), "2026-01-02"),
    ] {
        let changed = app.call(Method::PATCH, &edit, &admin, Some(edited)).await;
        assert_eq!(changed.status, 200, "{}", changed.text);
        let settings = json!({"settings": {"slippage_pct": "0.5", "dte": [0, 1, 2, 3, 4, 5, 6],
                                           "excluded_dates": [excluded]}});
        let adjusted = app.call(Method::POST, &path, &admin, Some(settings)).await;
        assert_eq!(adjusted.status, 201, "{}", adjusted.text);
        let mut metrics = adjusted.body["metrics"].clone();
        metrics.as_object_mut().unwrap().remove("family_trials");
        assert_eq!(
            metrics, base,
            "after the plan's row became {}",
            changed.text
        );
    }
    app.stop().await;
}
