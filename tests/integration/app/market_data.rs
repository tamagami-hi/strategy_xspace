use crate::app::{Auth, Reply, TestApp};
use crate::archive::fixtures;
use crate::store_jobs::settled;
use reqwest::Method;

const MARKET: &str = "/api/v1/market";

pub async fn signed_in() -> (TestApp, Auth) {
    let archive = fixtures();
    let root = archive.to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    settled(&app).await;
    (app, ann)
}

pub async fn get(app: &TestApp, auth: &Auth, path: &str) -> Reply {
    app.call(Method::GET, &format!("{MARKET}{path}"), auth, None)
        .await
}

#[tokio::test]
async fn an_index_with_no_chain_in_the_archive_has_no_days() {
    let (app, ann) = signed_in().await;
    let reply = get(&app, &ann, "/days?source=index:INDIAVIX").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let empty = serde_json::json!({"days": [], "minute_days": [], "minutes_unreadable": []});
    assert_eq!(reply.body, empty);
    app.stop().await;
}

#[tokio::test]
async fn days_lists_a_source_s_archived_days_with_their_trust() {
    let (app, ann) = signed_in().await;
    let reply = get(&app, &ann, "/days?source=index:NIFTY").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let days = reply.body["days"].as_array().unwrap();
    let dates: Vec<&str> = days
        .iter()
        .map(|day| day["date"].as_str().unwrap())
        .collect();
    assert_eq!(
        dates,
        ["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"]
    );
    let last = days.last().unwrap();
    assert_eq!(last["in_store"], false);
    assert_eq!(last["axis_trusted"], true);
    assert_eq!(last["schema_version"], 2);
    assert!(last["expiry"].is_string(), "{last}");
    app.stop().await;
}

#[tokio::test]
async fn an_unknown_source_is_refused() {
    let (app, ann) = signed_in().await;
    let refused = get(&app, &ann, "/days?source=nothing").await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    app.stop().await;
}

#[tokio::test]
async fn instruments_search_pages_and_each_opens_by_its_id() {
    let (app, ann) = signed_in().await;
    let reply = get(&app, &ann, "/instruments?q=NIFTY&kind=IDX&limit=5").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = reply.body["items"].as_array().unwrap();
    let spot = items
        .iter()
        .find(|item| item["underlying"] == "NIFTY")
        .unwrap();
    assert_eq!(spot["kind"], "IDX");
    let id = spot["security_id"].as_u64().unwrap();
    let opened = get(&app, &ann, &format!("/instruments/{id}")).await;
    assert_eq!(opened.status, 200, "{}", opened.text);
    assert_eq!(opened.body["key"], spot["key"]);
    let first = get(&app, &ann, "/instruments?kind=OPT&limit=2").await;
    assert_eq!(first.body["items"].as_array().unwrap().len(), 2);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let next = get(
        &app,
        &ann,
        &format!("/instruments?kind=OPT&limit=2&cursor={cursor}"),
    )
    .await;
    assert_ne!(next.body["items"][0], first.body["items"][0]);
    app.stop().await;
}

#[tokio::test]
async fn an_id_the_registry_lacks_is_not_found_and_a_bad_kind_refused() {
    let (app, ann) = signed_in().await;
    assert_eq!(get(&app, &ann, "/instruments/4000000000").await.status, 404);
    let refused = get(&app, &ann, "/instruments?kind=BOND").await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "bad_request");
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_the_routes_are_unconfigured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for path in ["/days?source=stocks", "/instruments", "/instruments/1"] {
        let reply = get(&app, &admin, path).await;
        assert_eq!(reply.status, 422, "{path}: {}", reply.text);
    }
    app.stop().await;
}

async fn with_matrices() -> (TestApp, Auth) {
    let archive = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs/regular");
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    settled(&app).await;
    (app, ann)
}

#[tokio::test]
async fn instruments_list_one_underlying_s_futures_of_a_day() {
    let (app, ann) = with_matrices().await;
    for underlying in ["M%26M", "NIFTY"] {
        let path = format!("/instruments?underlying={underlying}&kind=FUT&date=2026-10-29");
        let reply = get(&app, &ann, &path).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let items = reply.body["items"].as_array().unwrap();
        assert!(!items.is_empty(), "{underlying}: {}", reply.text);
        let name = underlying.replace("%26", "&");
        for item in items {
            assert_eq!(item["kind"], "FUT", "{item}");
            assert_eq!(item["underlying"], name.as_str(), "{item}");
            assert!(
                item["expiry"]
                    .as_str()
                    .is_some_and(|expiry| expiry >= "2026-10-29"),
                "{item}"
            );
        }
    }
    let spot = get(
        &app,
        &ann,
        "/instruments?underlying=M%26M&kind=EQ&date=2026-10-29",
    )
    .await;
    assert_eq!(
        spot.body["items"].as_array().unwrap().len(),
        1,
        "{}",
        spot.text
    );
    app.stop().await;
}
