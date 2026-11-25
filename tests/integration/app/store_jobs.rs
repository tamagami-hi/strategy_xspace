use crate::app::{Auth, Reply, TestApp};
use crate::archive::{archive_copy, fixtures};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::queue::{self, Kind};
use std::fs::File;
use std::time::{Duration as Wait, SystemTime};
use tempfile::TempDir;
use time::macros::datetime;

const TRANSCODE: &str = "/api/v1/admin/store/transcode";
const STORAGE: &str = "/api/v1/admin/storage";

pub struct Stored {
    pub app: TestApp,
    pub admin: Auth,
    _cache: TempDir,
}

pub async fn stored_with(budget: Option<&str>) -> Stored {
    let cache = tempfile::tempdir().unwrap();
    let archive = fixtures();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", budget),
    ];
    let app = TestApp::start_with(&changes).await;
    let admin = app.admin().await;
    Stored {
        app,
        admin,
        _cache: cache,
    }
}

pub async fn settled(app: &TestApp) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(30);
    loop {
        let registry = queue::has_pending(&app.pool, Kind::RegistryCheck).await;
        let transcode = queue::has_pending(&app.pool, Kind::Transcode).await;
        if !registry.unwrap() && !transcode.unwrap() {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "the jobs ran on");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    tokio::time::sleep(Wait::from_millis(100)).await;
}

pub async fn storage(app: &TestApp, admin: &Auth) -> Value {
    let reply = app.call(Method::GET, STORAGE, admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

pub fn dates(body: &Value) -> Vec<String> {
    let days = body["store"]["days"].as_array().unwrap();
    let dates = days
        .iter()
        .map(|day| day["date"].as_str().unwrap().to_string());
    dates.collect()
}

pub async fn transcodes(app: &TestApp) -> Vec<(Value, String, Option<Value>)> {
    sqlx::query_as(
        "select target, status, progress from jobs where kind = 'transcode' order by created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn check_again(app: &TestApp, admin: &Auth) {
    let check = "/api/v1/admin/market/registry-check";
    let asked = app.call(Method::POST, check, admin, Some(json!({}))).await;
    assert!(asked.status < 300, "{}", asked.text);
    settled(app).await;
}

pub async fn ask(app: &TestApp, admin: &Auth, from: &str, to: &str) -> Reply {
    let body = json!({"from": from, "to": to});
    app.call(Method::POST, TRANSCODE, admin, Some(body)).await
}

#[tokio::test]
async fn days_newly_registered_are_transcoded_after_the_check_when_a_budget_is_set() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let found = transcodes(&work.app).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].1, "done", "{found:?}");
    let body = storage(&work.app, &work.admin).await;
    let stored = dates(&body);
    assert!(
        stored.contains(&"2026-10-29".to_string()),
        "{body} {found:?}"
    );
    assert!(body["store"]["used_bytes"].as_u64().unwrap() > 0);
    work.app.stop().await;
}

#[tokio::test]
async fn with_no_budget_nothing_is_transcoded() {
    let work = stored_with(None).await;
    settled(&work.app).await;
    assert_eq!(transcodes(&work.app).await.len(), 0);
    let refused = ask(&work.app, &work.admin, "2026-08-27", "2026-10-29").await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "unconfigured");
    work.app.stop().await;
}

#[tokio::test]
async fn a_requested_range_builds_its_days_skips_those_stored_and_is_audited() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let before = dates(&storage(&work.app, &work.admin).await);
    let evict = "/api/v1/admin/store/evict";
    let body = json!({"dates": ["2026-10-29"]});
    let evicted = work
        .app
        .call(Method::POST, evict, &work.admin, Some(body))
        .await;
    assert_eq!(evicted.status, 200, "{}", evicted.text);
    let asked = ask(&work.app, &work.admin, "2026-09-01", "2026-10-29").await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    assert_eq!(asked.body["days"], 2);
    settled(&work.app).await;
    let found = transcodes(&work.app).await;
    let (_, status, progress) = found.last().unwrap();
    assert_eq!(status, "done", "{found:?}");
    let progress = progress.as_ref().unwrap();
    assert_eq!(progress["built"], json!(["2026-10-29"]), "{progress}");
    assert_eq!(progress["already"], json!(["2026-09-01"]), "{progress}");
    assert_eq!(dates(&storage(&work.app, &work.admin).await), before);
    let audited: i64 = sqlx::query_scalar(
        "select count(*) from audit_events where action = 'store_transcode_requested'",
    )
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 1);
    work.app.stop().await;
}

#[tokio::test]
async fn a_stored_day_whose_source_changed_is_rebuilt_and_then_counts_as_stored() {
    let (cache, archive) = (tempfile::tempdir().unwrap(), archive_copy());
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.path().to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", Some("1")),
    ];
    let app = TestApp::start_with(&changes).await;
    let admin = app.admin().await;
    settled(&app).await;
    let file = archive.path().join("INDICES/NIFTY/2026-10-29.bin.zst");
    File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(SystemTime::now())
        .unwrap();
    let before = dates(&storage(&app, &admin).await);
    let asked = ask(&app, &admin, "2026-10-29", "2026-10-29").await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    settled(&app).await;
    let found = transcodes(&app).await;
    let (_, status, progress) = found.last().unwrap();
    assert_eq!(status, "done", "{found:?}");
    let progress = progress.as_ref().unwrap();
    assert_eq!(progress["built"], json!(["2026-10-29"]), "{progress}");
    assert_eq!(progress["already"], json!([]), "{progress}");
    assert_eq!(dates(&storage(&app, &admin).await), before);
    let again = ask(&app, &admin, "2026-10-29", "2026-10-29").await;
    assert_eq!(again.status, 202, "{}", again.text);
    settled(&app).await;
    let found = transcodes(&app).await;
    let progress = found.last().unwrap().2.as_ref().unwrap();
    assert_eq!(progress["already"], json!(["2026-10-29"]), "{progress}");
    app.stop().await;
}

#[tokio::test]
async fn a_range_with_no_archived_day_or_backwards_is_refused() {
    let work = stored_with(Some("1")).await;
    for (from, to) in [("2020-01-01", "2020-01-31"), ("2026-10-29", "2026-09-01")] {
        let refused = ask(&work.app, &work.admin, from, to).await;
        assert_eq!(refused.status, 400, "{}", refused.text);
        assert_eq!(refused.body["error"]["code"], "validation_failed");
    }
    work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_transcode_asked_in_the_session_waits_for_the_close() {
    let cache = tempfile::tempdir().unwrap();
    let archive = fixtures();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", Some("1")),
    ];
    let morning = datetime!(2026-10-30 11:00:00 +05:30);
    let app = TestApp::start_held(morning, &changes).await;
    let admin = app.admin().await;
    let asked = ask(&app, &admin, "2026-09-01", "2026-10-29").await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    tokio::time::sleep(Wait::from_millis(200)).await;
    let found = transcodes(&app).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1, "queued");
    assert_eq!(dates(&storage(&app, &admin).await), Vec::<String>::new());
    app.stop().await;
}

#[tokio::test]
async fn health_and_the_market_page_count_the_stored_days() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let days = dates(&storage(&work.app, &work.admin).await).len();
    assert!(days > 0);
    let url = format!("http://{}/health", work.app.addr);
    let health: Value = reqwest::get(url).await.unwrap().json().await.unwrap();
    assert_eq!(health["store_days"], days);
    assert_eq!(health["archive_days"], 4);
    let market = "/api/v1/admin/market";
    let body = work
        .app
        .call(Method::GET, market, &work.admin, None)
        .await
        .body;
    assert_eq!(body["store"]["configured"], true);
    assert_eq!(body["store"]["stored_days"], days);
    work.app.stop().await;
}

#[tokio::test]
async fn a_source_that_arrives_after_its_day_was_stored_joins_it_at_the_next_check() {
    let (cache, archive) = (tempfile::tempdir().unwrap(), archive_copy());
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.path().to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", Some("1")),
    ];
    let app = TestApp::start_with(&changes).await;
    let admin = app.admin().await;
    settled(&app).await;
    let sensex = "INDICES/SENSEX/2026-10-29.bin.zst";
    std::fs::create_dir_all(archive.path().join("INDICES/SENSEX")).unwrap();
    std::fs::copy(
        fixtures().join("../sensex").join(sensex),
        archive.path().join(sensex),
    )
    .unwrap();
    check_again(&app, &admin).await;
    let found = transcodes(&app).await;
    let (target, status, progress) = found.last().unwrap();
    assert_eq!(status, "done", "{found:?}");
    assert_eq!(target, &json!({"dates": ["2026-10-29"]}));
    let progress = progress.as_ref().unwrap();
    assert_eq!(progress["built"], json!(["2026-10-29"]), "{progress}");
    let built = found.len();
    check_again(&app, &admin).await;
    assert_eq!(transcodes(&app).await.len(), built);
    app.stop().await;
}

#[tokio::test]
async fn a_day_already_stored_without_a_registered_source_is_queued_by_the_next_check() {
    let (cache, archive) = (tempfile::tempdir().unwrap(), archive_copy());
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.path().to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", Some("1")),
    ];
    let app = TestApp::start_with(&changes).await;
    let admin = app.admin().await;
    settled(&app).await;
    let sensex = "INDICES/SENSEX/2026-10-29.bin.zst";
    std::fs::create_dir_all(archive.path().join("INDICES/SENSEX")).unwrap();
    std::fs::copy(
        fixtures().join("../sensex").join(sensex),
        archive.path().join(sensex),
    )
    .unwrap();
    sqlx::query("update settings set value = 'null' where key = 'cache_budget_gib'")
        .execute(&app.pool)
        .await
        .unwrap();
    let before = transcodes(&app).await.len();
    check_again(&app, &admin).await;
    assert_eq!(transcodes(&app).await.len(), before);
    sqlx::query("update settings set value = '1' where key = 'cache_budget_gib'")
        .execute(&app.pool)
        .await
        .unwrap();
    check_again(&app, &admin).await;
    let found = transcodes(&app).await;
    assert_eq!(found.len(), before + 1, "{found:?}");
    let progress = found.last().unwrap().2.as_ref().unwrap();
    assert_eq!(progress["built"], json!(["2026-10-29"]), "{progress}");
    app.stop().await;
}
