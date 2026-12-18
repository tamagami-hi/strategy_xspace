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
    let empty = serde_json::json!({
        "days": [],
        "minute_days": [],
        "minute_expiries": {},
        "minutes_unreadable": []
    });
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

fn keys_of(reply: &Reply) -> Vec<String> {
    let items = reply.body["items"].as_array().unwrap();
    let keys = items
        .iter()
        .map(|item| item["key"].as_str().unwrap().to_string());
    keys.collect()
}

#[tokio::test]
async fn instruments_list_one_underlying_s_day_by_key_and_open_each_by_its_key() {
    let (app, ann) = signed_in().await;
    let day = "/instruments?underlying=NIFTY&date=2026-10-29&limit=2";
    let first = get(&app, &ann, day).await;
    assert_eq!(first.status, 200, "{}", first.text);
    let keys = keys_of(&first);
    assert_eq!(keys.len(), 2);
    assert!(first.body["items"][0].get("security_id").is_none());
    let cursor = first.body["next_cursor"].as_str().unwrap();
    assert_eq!(cursor, keys[1]);
    let next = get(&app, &ann, &format!("{day}&cursor={cursor}")).await;
    assert_eq!(next.status, 200, "{}", next.text);
    let parse = |text: &str| ssp_core::instrument::InstrumentKey::parse(text).unwrap();
    for key in keys_of(&next) {
        assert!(parse(&key) > parse(cursor), "{key} after {cursor}");
        assert!(!keys.contains(&key));
    }
    for item in first.body["items"].as_array().unwrap() {
        let key = item["key"].as_str().unwrap();
        let encoded = key.replace(':', "%3A");
        let opened = get(&app, &ann, &format!("/instruments?key={encoded}")).await;
        assert_eq!(opened.status, 200, "{}", opened.text);
        let mut row = opened.body.clone();
        assert!(row["attributes"].is_object(), "{row}");
        row.as_object_mut().unwrap().remove("attributes");
        assert_eq!(&row, item);
    }
    app.stop().await;
}

#[tokio::test]
async fn a_key_no_scan_holds_is_not_found_and_a_bad_kind_refused() {
    let (app, ann) = signed_in().await;
    let absent = "/instruments?key=OPT%3ANFO%3ANIFTY%3A2031-01-01%3A2420000%3ACE";
    let missing = get(&app, &ann, absent).await;
    assert_eq!(missing.status, 404, "{}", missing.text);
    assert_eq!(missing.body["error"]["code"], "not_found");
    let refused = get(
        &app,
        &ann,
        "/instruments?underlying=NIFTY&date=2026-10-29&kind=BOND",
    )
    .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "bad_request");
    app.stop().await;
}

#[tokio::test]
async fn a_listing_needs_an_underlying_and_a_day_or_an_expiry() {
    let (app, ann) = signed_in().await;
    let underlying = serde_json::json!({"path": "underlying", "problem": "required"});
    let day = serde_json::json!({"path": "date", "problem": "a date or an expiry is required"});
    for (path, details) in [
        ("/instruments", vec![underlying.clone(), day.clone()]),
        ("/instruments?underlying=NIFTY", vec![day.clone()]),
        ("/instruments?date=2026-10-29", vec![underlying.clone()]),
        ("/instruments?expiry=2026-11-03", vec![underlying]),
    ] {
        let reply = get(&app, &ann, path).await;
        assert_eq!(reply.status, 400, "{path}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], "validation_failed", "{path}");
        assert_eq!(
            reply.body["error"]["details"],
            serde_json::json!(details),
            "{path}"
        );
    }
    let beside = get(
        &app,
        &ann,
        "/instruments?key=IDX%3ANSE%3ANIFTY&underlying=NIFTY",
    )
    .await;
    assert_eq!(beside.status, 400, "{}", beside.text);
    assert_eq!(beside.body["error"]["code"], "validation_failed");
    assert_eq!(beside.body["error"]["details"][0]["path"], "underlying");
    app.stop().await;
}

#[tokio::test]
async fn a_text_that_is_no_key_is_refused_by_its_error_name() {
    let (app, ann) = signed_in().await;
    for (path, code, field) in [
        ("/instruments?key=72", "key_malformed", "key"),
        ("/instruments?key=BOND%3ANSE%3AX", "key_unknown_kind", "key"),
        (
            "/instruments?key=EQ%3ANSE%3AABCDEFGHIJKLMNOP",
            "key_out_of_range",
            "key",
        ),
        (
            "/instruments?key=OPT%3ANFO%3ARELIANCE%3A2026-11-27%3A100000%3ACE",
            "key_kind_mismatch",
            "key",
        ),
        (
            "/instruments?underlying=NIFTY&date=2026-10-29&cursor=72",
            "key_malformed",
            "cursor",
        ),
    ] {
        let reply = get(&app, &ann, path).await;
        assert_eq!(reply.status, 400, "{path}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], code, "{path}");
        assert_eq!(reply.body["error"]["details"][0]["path"], field, "{path}");
    }
    assert_eq!(get(&app, &ann, "/instruments/72").await.status, 404);
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_the_routes_are_unconfigured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for path in [
        "/days?source=stocks",
        "/instruments",
        "/instruments?key=IDX:NSE:NIFTY",
    ] {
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
    for (underlying, kind) in [("M%26M", "SFUT"), ("NIFTY", "FUT")] {
        let path = format!("/instruments?underlying={underlying}&kind={kind}&date=2026-10-29");
        let reply = get(&app, &ann, &path).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let items = reply.body["items"].as_array().unwrap();
        assert!(!items.is_empty(), "{underlying}: {}", reply.text);
        let name = underlying.replace("%26", "&");
        for item in items {
            assert_eq!(item["kind"], kind, "{item}");
            assert_eq!(item["underlying"], name.as_str(), "{item}");
            assert!(
                item["expiry"]
                    .as_str()
                    .is_some_and(|expiry| expiry >= "2026-10-29"),
                "{item}"
            );
        }
    }
    let none = get(
        &app,
        &ann,
        "/instruments?underlying=M%26M&kind=FUT&date=2026-10-29",
    )
    .await;
    assert_eq!(none.body["items"], serde_json::json!([]), "{}", none.text);
    let spot = get(
        &app,
        &ann,
        "/instruments?underlying=M%26M&kind=EQ&date=2026-10-29",
    )
    .await;
    let items = spot.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{}", spot.text);
    assert_eq!(items[0]["key"], "EQ:NSE:M&M");
    let opened = get(&app, &ann, "/instruments?key=EQ%3ANSE%3AM%26M").await;
    assert_eq!(opened.status, 200, "{}", opened.text);
    assert_eq!(opened.body["key"], "EQ:NSE:M&M");
    assert!(
        opened.body["attributes"]["kite_token"].is_string(),
        "{}",
        opened.text
    );
    app.stop().await;
}
