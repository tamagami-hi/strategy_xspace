use super::*;
use crate::app::Auth;
use crate::lot_refresh::{FILE, FRIDAY_NINE, once_ended, served};
use axum::http::StatusCode;
use reqwest::Method;
use serde_json::Value;

const COVERAGE: &str = "/api/v1/admin/lot-days";
const DOWNLOADS: &str = "/api/v1/admin/lot-days/downloads";
const DAY: &str = "/api/v1/admin/lot-days/2026-10-29";

async fn read_days(folders: &[&str]) -> (TestApp, TempDir) {
    let span = TempDir::new().unwrap();
    for folder in folders {
        store_day(span.path(), folder, Some(&gzipped(NSE_FIXTURE)));
    }
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", folders.len() as i64).await;
    (app, span)
}

async fn get(app: &TestApp, auth: &Auth, path: &str) -> Value {
    let reply = app.call(Method::GET, path, auth, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

fn keys(items: &Value) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            format!(
                "{}:{}:{}",
                item["underlying"], item["instrument_kind"], item["expiry_date"]
            )
        })
        .collect()
}

#[tokio::test]
async fn a_plain_user_is_refused_every_lot_days_route() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "trader").await;
    for path in [COVERAGE, DOWNLOADS, DAY] {
        let reply = app.call(Method::GET, path, &user, None).await;
        assert_eq!(reply.status, 403, "{path}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], "forbidden");
    }
    app.stop().await;
}

#[tokio::test]
async fn a_day_that_is_not_a_date_or_a_cursor_not_given_is_refused() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for path in [
        "/api/v1/admin/lot-days/2026-13-01",
        "/api/v1/admin/lot-days/2026-10-29?cursor=bm90IG9uZQ",
        "/api/v1/admin/lot-days/2026-10-29?underlying=two%20words",
        "/api/v1/admin/lot-days?limit=0",
        "/api/v1/admin/lot-days/downloads?cursor=x",
    ] {
        let reply = app.call(Method::GET, path, &admin, None).await;
        assert_eq!(reply.status, 400, "{path}: {}", reply.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn a_day_s_lots_are_paged_in_contract_order_and_narrowed_by_underlying() {
    let (app, _span) = read_days(&["2026-10-29"]).await;
    let admin = app.admin().await;
    let whole = get(&app, &admin, DAY).await;
    assert_eq!(whole["total"], 5, "only the underlyings the registry holds");
    let mut walked = Vec::new();
    let mut path = format!("{DAY}?limit=2");
    loop {
        let page = get(&app, &admin, &path).await;
        walked.extend(keys(&page["items"]));
        match page["next_cursor"].as_str() {
            Some(cursor) => path = format!("{DAY}?limit=2&cursor={cursor}"),
            None => break,
        }
    }
    assert_eq!(walked, keys(&whole["items"]));
    assert_eq!(walked[0], "\"BANKNIFTY\":\"index_future\":\"2026-11-24\"");
    let first = &whole["items"][0];
    assert_eq!(first["source"], "nse");
    assert_eq!(first["dhan_lot"], Value::Null);
    assert_eq!(first["disagrees"], false);
    let nifty = get(&app, &admin, &format!("{DAY}?underlying=NIFTY")).await;
    assert_eq!(nifty["total"], 3);
    app.stop().await;
}

#[tokio::test]
async fn the_coverage_lists_each_market_day_newest_first_with_what_each_source_gave() {
    let (app, _span) = read_days(&["2026-10-28", "2026-10-30.partial"]).await;
    let admin = app.admin().await;
    let coverage = get(&app, &admin, COVERAGE).await;
    let days: Vec<(Value, bool, bool)> = coverage["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            (
                day["date"].clone(),
                day["nse"].is_object(),
                day["dhan"].is_object(),
            )
        })
        .collect();
    assert_eq!(
        days,
        [
            (Value::from("2026-10-30"), true, false),
            (Value::from("2026-10-29"), false, false),
            (Value::from("2026-10-28"), true, false),
        ]
    );
    let nse = &coverage["items"][2]["nse"];
    assert_eq!(nse["file"], "NSE_FO_contract_28102026.csv.gz");
    assert_eq!(nse["lots"], 11);
    assert_eq!(nse["error"], Value::Null);
    let paged = get(&app, &admin, &format!("{COVERAGE}?limit=1")).await;
    let cursor = paged["next_cursor"].as_str().unwrap().to_string();
    let next = get(&app, &admin, &format!("{COVERAGE}?limit=1&cursor={cursor}")).await;
    assert_eq!(next["items"][0]["date"], "2026-10-29");
    app.stop().await;
}

#[tokio::test]
async fn the_downloads_are_listed_newest_first_with_their_results() {
    let url = served(StatusCode::OK, FILE).await;
    let span = TempDir::new().unwrap();
    let app = app_with_span(FRIDAY_NINE, &fixtures(), span.path(), Some(&url)).await;
    once_ended(&app, 1).await;
    let admin = app.admin().await;
    let asked = app
        .call(
            Method::POST,
            "/api/v1/admin/market/lot-refresh",
            &admin,
            None,
        )
        .await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    once_ended(&app, 2).await;
    let listed = get(&app, &admin, DOWNLOADS).await;
    assert_eq!(listed["total"], 2);
    let items = listed["items"].as_array().unwrap();
    assert_eq!(items[0]["job_id"], asked.body["job_id"]);
    for item in items {
        assert_eq!(item["date"], "2026-10-30");
        assert_eq!(item["status"], "done");
        assert_eq!(item["summary"]["lots"], 9);
        assert!(item["finished_ts"].is_number());
    }
    let paged = get(&app, &admin, &format!("{DOWNLOADS}?limit=1")).await;
    let cursor = paged["next_cursor"].as_str().unwrap().to_string();
    let next = get(
        &app,
        &admin,
        &format!("{DOWNLOADS}?limit=1&cursor={cursor}"),
    )
    .await;
    assert_eq!(next["items"][0]["job_id"], items[1]["job_id"]);
    app.stop().await;
}
