use crate::app::{Auth, Reply, TestApp};
use crate::store_jobs::{dates, settled, storage, stored_with};
use reqwest::Method;
use serde_json::{Value, json};

const BUDGET: &str = "/api/v1/admin/storage/budget";
const EVICT: &str = "/api/v1/admin/store/evict";

async fn budget(app: &TestApp, admin: &Auth, value: Value) -> Reply {
    let body = json!({"cache_budget_gib": value});
    app.call(Method::PUT, BUDGET, admin, Some(body)).await
}

async fn audited(app: &TestApp, action: &str) -> Vec<Value> {
    sqlx::query_scalar("select detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_page_says_the_store_is_unconfigured_and_each_route_refuses() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let body = storage(&app, &admin).await;
    assert_eq!(body["store"]["configured"], false);
    assert!(body["store"]["budget_gib"].is_null());
    let evicted = json!({"dates": ["2026-10-29"]});
    for reply in [
        budget(&app, &admin, json!(1)).await,
        app.call(Method::POST, EVICT, &admin, Some(evicted)).await,
    ] {
        assert_eq!(reply.status, 422, "{}", reply.text);
        assert_eq!(reply.body["error"]["code"], "unconfigured");
    }
    app.stop().await;
}

#[tokio::test]
async fn the_budget_seeds_once_and_each_change_is_audited_with_what_it_was() {
    let work = stored_with(Some("2")).await;
    let (app, admin) = (&work.app, &work.admin);
    assert_eq!(storage(app, admin).await["store"]["budget_gib"], 2);
    let changed = budget(app, admin, json!(3)).await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    assert_eq!(storage(app, admin).await["store"]["budget_gib"], 3);
    assert_eq!(
        audited(app, "cache_budget_changed").await,
        [json!({"cache_budget_gib": 3, "was": 2})]
    );
    work.app.stop().await;
}

#[tokio::test]
async fn a_budget_that_is_no_whole_number_of_gib_is_refused() {
    let work = stored_with(Some("2")).await;
    for bad in [json!(-1), json!(1.5), json!("2"), json!(null)] {
        let refused = budget(&work.app, &work.admin, bad.clone()).await;
        assert_eq!(refused.status, 400, "{bad}: {}", refused.text);
        assert_eq!(refused.body["error"]["code"], "validation_failed");
    }
    assert_eq!(
        storage(&work.app, &work.admin).await["store"]["budget_gib"],
        2
    );
    work.app.stop().await;
}

#[tokio::test]
async fn lowering_the_budget_evicts_at_once() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let (app, admin) = (&work.app, &work.admin);
    let held = dates(&storage(app, admin).await);
    assert!(!held.is_empty());
    let lowered = budget(app, admin, json!(0)).await;
    assert_eq!(lowered.status, 200, "{}", lowered.text);
    assert_eq!(
        lowered.body["evicted"].as_array().unwrap().len(),
        held.len()
    );
    let body = storage(app, admin).await;
    assert_eq!(dates(&body), Vec::<String>::new());
    assert_eq!(body["store"]["used_bytes"], 0);
    work.app.stop().await;
}

#[tokio::test]
async fn a_named_day_is_evicted_and_audited_and_the_rest_stay() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let (app, admin) = (&work.app, &work.admin);
    let held = dates(&storage(app, admin).await);
    assert!(held.len() >= 2, "{held:?}");
    let body = json!({"dates": [held[0]]});
    let evicted = app.call(Method::POST, EVICT, admin, Some(body)).await;
    assert_eq!(evicted.status, 200, "{}", evicted.text);
    assert_eq!(evicted.body["evicted"], json!([held[0]]));
    assert_eq!(dates(&storage(app, admin).await), held[1..]);
    assert_eq!(audited(app, "store_evicted").await.len(), 1);
    work.app.stop().await;
}

#[tokio::test]
async fn a_date_that_is_no_date_refuses_the_eviction() {
    let work = stored_with(Some("1")).await;
    let body = json!({"dates": ["soon"]});
    let refused = work
        .app
        .call(Method::POST, EVICT, &work.admin, Some(body))
        .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    work.app.stop().await;
}

#[tokio::test]
async fn the_page_reports_each_disk_s_free_space() {
    let work = stored_with(Some("1")).await;
    let body = storage(&work.app, &work.admin).await;
    let disks = body["disks"].as_array().unwrap();
    assert_eq!(disks.len(), 2, "{body}");
    for disk in disks {
        assert!(disk["path"].is_string());
        assert!(disk["free_bytes"].as_u64().unwrap() > 0);
        let (free, total) = (disk["free_bytes"].as_u64(), disk["total_bytes"].as_u64());
        assert!(free <= total, "{disk}");
    }
    work.app.stop().await;
}

#[tokio::test]
async fn the_storage_overview_names_the_memory_figures() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let memory = storage(&app, &admin).await["memory"].clone();
    let names = [
        "current_bytes",
        "current_unknown",
        "peak_bytes",
        "peak_unknown",
        "allocator",
        "allocated_bytes",
        "resident_bytes",
        "allocator_unknown",
    ];
    let mut held: Vec<&str> = memory
        .as_object()
        .unwrap_or_else(|| panic!("{memory}"))
        .keys()
        .map(String::as_str)
        .collect();
    held.sort_unstable();
    let mut wanted = names.to_vec();
    wanted.sort_unstable();
    assert_eq!(held, wanted);
    for figure in ["current", "peak"] {
        let (bytes, unknown) = (
            &memory[format!("{figure}_bytes")],
            &memory[format!("{figure}_unknown")],
        );
        assert!(
            bytes.is_u64() && unknown.is_null() || bytes.is_null() && unknown.is_string(),
            "{memory}"
        );
    }
    if cfg!(feature = "jemalloc") {
        assert_eq!(memory["allocator"], "jemalloc");
        let (allocated, resident) = (&memory["allocated_bytes"], &memory["resident_bytes"]);
        let allocated = allocated.as_u64().unwrap_or_else(|| panic!("{memory}"));
        assert!(
            allocated > 0 && resident.as_u64().unwrap() >= allocated,
            "{memory}"
        );
    } else {
        assert_eq!(memory["allocator"], "system");
        for none in ["allocated_bytes", "resident_bytes", "allocator_unknown"] {
            assert!(memory[none].is_null(), "{memory}");
        }
    }
    let plain = app.user(&admin, "plain").await;
    let refused = app
        .call(Method::GET, "/api/v1/admin/storage", &plain, None)
        .await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    app.stop().await;
}
