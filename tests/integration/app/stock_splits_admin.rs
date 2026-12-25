use crate::app::{Auth, Reply, TestApp};
use crate::runs_hybrid_stock::stock_app;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};

const SPLITS: &str = "/api/v1/admin/stock-splits";

fn row(first_day: &str, (new, old): (i64, i64), kind: &str) -> Value {
    json!({
        "symbol": "M&M", "first_day": first_day, "new_shares": new, "old_shares": old,
        "kind": kind, "source": "NSE circular", "note": "",
    })
}

async fn sent(
    app: &TestApp,
    auth: &Auth,
    method: Method,
    (path, body): (&str, Option<Value>),
) -> Reply {
    app.call(method, path, auth, body).await
}

async fn lot_known(app: &TestApp, admin: &Auth) {
    let lot = json!({
        "underlying": "M&M", "instrument_kind": "equity", "lot_size": 1,
        "first_expiry": "2026-10-01", "note": "test",
    });
    let path = "/api/v1/admin/lot-sizes";
    let known = sent(app, admin, Method::POST, (path, Some(lot))).await;
    assert_eq!(known.status, 201, "{}", known.text);
}

async fn stock_of(app: &TestApp, auth: &Auth) -> Value {
    let all = sent(app, auth, Method::GET, ("/api/v1/market/underlyings", None)).await;
    let stocks = all.body["underlyings"].as_array().unwrap();
    let own = stocks.iter().find(|entry| entry["name"] == "M&M");
    own.unwrap()["splits"].clone()
}

#[tokio::test]
async fn the_admin_enters_edits_confirms_and_removes_a_split_and_each_is_audited() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let first = row("2026-10-29", (4, 2), "split");
    let added = sent(&app, &admin, Method::POST, (SPLITS, Some(first.clone()))).await;
    assert_eq!(added.status, 201, "{}", added.text);
    let ratio = [&added.body["new_shares"], &added.body["old_shares"]];
    assert_eq!(ratio, [2, 1]);
    assert_eq!(added.body["confirmed_ts"], Value::Null);
    assert_eq!(added.body["entered_by"]["username"], "admin");
    assert_eq!(stock_of(&app, &admin).await[0]["confirmed"], false);
    let again = sent(&app, &admin, Method::POST, (SPLITS, Some(first))).await;
    assert_eq!(again.status, 409, "{}", again.text);
    let one = format!("{SPLITS}/{}", added.body["id"]);
    let bonus = row("2026-10-30", (2, 1), "bonus");
    let edited = sent(&app, &admin, Method::PATCH, (&one, Some(bonus.clone()))).await;
    assert_eq!(edited.status, 200, "{}", edited.text);
    let edits = [&edited.body["first_day"], &edited.body["kind"]];
    assert_eq!(edits, ["2026-10-30", "bonus"]);
    let confirming = format!("{one}/confirm");
    let mut old = bonus.clone();
    old["first_day"] = json!("2026-10-29");
    let mut other = bonus.clone();
    other["kind"] = json!("split");
    for seen in [old, other] {
        let stale = sent(&app, &admin, Method::POST, (&confirming, Some(seen))).await;
        assert_eq!(stale.status, 409, "{}", stale.text);
        let detail = &stale.body["error"]["details"][0];
        assert_eq!(detail["path"], "M&M");
        let words = "now 2 for 1 on 2026-10-30, bonus, not confirmed";
        assert_eq!(detail["problem"], words);
        let now = &detail["row"];
        assert_eq!(now["first_day"], "2026-10-30");
        assert_eq!(now["confirmed_ts"], Value::Null);
    }
    let seen = Some(bonus.clone());
    let confirmed = sent(&app, &admin, Method::POST, (&confirming, seen)).await;
    assert_eq!(confirmed.status, 200, "{}", confirmed.text);
    assert_eq!(confirmed.body["confirmed_by"]["username"], "admin");
    assert_eq!(stock_of(&app, &admin).await[0]["confirmed"], true);
    for (method, call) in [
        (Method::PATCH, (one.as_str(), Some(bonus.clone()))),
        (Method::POST, (confirming.as_str(), Some(bonus.clone()))),
    ] {
        let refused = sent(&app, &admin, method, call).await;
        assert_eq!(refused.status, 409, "{}", refused.text);
    }
    let removed = sent(&app, &admin, Method::DELETE, (&one, None)).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    let listed = sent(&app, &admin, Method::GET, (SPLITS, None)).await;
    assert_eq!(listed.body["items"], json!([]));
    assert_eq!(stock_of(&app, &admin).await, Value::Null);
    let gone = sent(&app, &admin, Method::DELETE, (&one, None)).await;
    assert_eq!(gone.status, 404, "{}", gone.text);
    let back = sent(&app, &admin, Method::POST, (SPLITS, Some(bonus))).await;
    assert_eq!(back.status, 201, "{}", back.text);
    let actions: Vec<String> = sqlx::query_scalar(
        "select action from audit_events where target_kind = 'stock_split' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let expected = ["entered", "changed", "confirmed", "removed", "entered"];
    assert_eq!(
        actions,
        expected.map(|action| format!("stock_split_{action}"))
    );
    app.stop().await;
}

#[tokio::test]
async fn a_row_of_unknown_kind_is_confirmed_only_as_a_split_or_a_bonus() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let mut unknown = row("2026-10-30", (2, 1), "split");
    unknown["kind"] = Value::Null;
    let added = sent(&app, &admin, Method::POST, (SPLITS, Some(unknown.clone()))).await;
    assert_eq!(added.status, 201, "{}", added.text);
    assert_eq!(added.body["kind"], Value::Null);
    let confirming = format!("{SPLITS}/{}/confirm", added.body["id"]);
    let call = (confirming.as_str(), Some(unknown.clone()));
    let refused = sent(&app, &admin, Method::POST, call).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(refused.body["error"]["details"][0]["path"], "kind");
    unknown["kind"] = json!("bonus");
    let call = (confirming.as_str(), Some(unknown));
    let confirmed = sent(&app, &admin, Method::POST, call).await;
    assert_eq!(confirmed.status, 200, "{}", confirmed.text);
    assert_eq!(confirmed.body["kind"], "bonus");
    let kept = sqlx::query("update stock_splits set kind = null")
        .execute(&app.pool)
        .await;
    assert!(kept.is_err(), "a confirmed row has a kind");
    app.stop().await;
}

#[tokio::test]
async fn a_split_that_cannot_be_one_is_refused_field_by_field() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let mut unknown = row("2026-10-30", (2, 1), "split");
    unknown["symbol"] = json!("NOSUCH");
    let cases = [
        (row("2026-10-30", (1, 1), "split"), "new_shares"),
        (row("2026-10-30", (1, 2), "bonus"), "new_shares"),
        (row("2026-10-30", (2, 0), "split"), "old_shares"),
        (row("2026-10-30", (2, 1), "merger"), "kind"),
        (row("30 October", (2, 1), "split"), "first_day"),
        (unknown, "symbol"),
    ];
    for (body, path) in cases {
        let refused = sent(&app, &admin, Method::POST, (SPLITS, Some(body))).await;
        assert_eq!(refused.status, 400, "{path}: {}", refused.text);
        let detail = &refused.body["error"]["details"][0];
        assert_eq!(detail["path"], path, "{}", refused.text);
    }
    app.stop().await;
}

fn demerger(factor: &str) -> Value {
    json!({
        "symbol": "M&M", "first_day": "2026-10-30", "event": "demerger", "factor": factor,
        "source": "NSE's close of 2026-10-29 over the held close", "note": "757.25 over 284.31",
    })
}

#[tokio::test]
async fn a_demerger_is_entered_by_its_factor_confirmed_and_read_back() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let entered = Some(demerger("2.6634"));
    let added = sent(&app, &admin, Method::POST, (SPLITS, entered)).await;
    assert_eq!(added.status, 201, "{}", added.text);
    let ratio = [&added.body["new_shares"], &added.body["old_shares"]];
    assert_eq!(ratio, [13_317, 5_000]);
    let named = [&added.body["event"], &added.body["kind"]];
    assert_eq!(named, ["demerger", "split"]);
    let one = format!("{SPLITS}/{}", added.body["id"]);
    let edited = Some(demerger("2.663401"));
    let edited = sent(&app, &admin, Method::PATCH, (&one, edited)).await;
    assert_eq!(edited.status, 200, "{}", edited.text);
    let confirming = format!("{one}/confirm");
    let mut as_a_split = edited.body.clone();
    as_a_split["event"] = Value::Null;
    let call = (confirming.as_str(), Some(as_a_split));
    let stale = sent(&app, &admin, Method::POST, call).await;
    assert_eq!(stale.status, 409, "{}", stale.text);
    let words = "now 2663401 for 1000000 on 2026-10-30, demerger, not confirmed";
    assert_eq!(stale.body["error"]["details"][0]["problem"], words);
    let call = (confirming.as_str(), Some(edited.body.clone()));
    let confirmed = sent(&app, &admin, Method::POST, call).await;
    assert_eq!(confirmed.status, 200, "{}", confirmed.text);
    let kept = stock_of(&app, &admin).await[0].clone();
    let kept = [&kept["event"], &kept["kind"], &kept["confirmed"]];
    assert_eq!(kept, [&json!("demerger"), &json!("split"), &json!(true)]);
    let rows = ssp_app::db::stock_splits::rows(&app.pool).await.unwrap();
    assert_eq!(rows[0].words(), "demerger of 2026-10-30");
    let as_a_bonus = "update stock_splits set kind = 'bonus'";
    let refused = sqlx::query(as_a_bonus).execute(&app.pool).await;
    assert!(refused.is_err(), "release 1.10.0 must read it as a split");
    app.stop().await;
}

#[tokio::test]
async fn a_factor_that_cannot_be_told_from_a_premium_is_refused() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let with = |path: &str, value: Value| {
        let mut body = demerger("2.6634");
        body[path] = value;
        body
    };
    let mut on_a_split = row("2026-10-30", (2, 1), "split");
    on_a_split["factor"] = json!("2.5");
    let mut cases = vec![
        (with("event", json!("merger")), "event"),
        (with("kind", json!("bonus")), "kind"),
        (with("new_shares", json!(2)), "new_shares"),
        (on_a_split, "factor"),
    ];
    for factor in ["1.01", "1.0199999", "101", "0.5", "-2", "2.", "two", ""] {
        cases.push((demerger(factor), "factor"));
    }
    for (body, path) in cases {
        let shown = body.to_string();
        let refused = sent(&app, &admin, Method::POST, (SPLITS, Some(body))).await;
        assert_eq!(refused.status, 400, "{shown}: {}", refused.text);
        let detail = &refused.body["error"]["details"][0];
        assert_eq!(detail["path"], path, "{shown}: {}", refused.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn two_events_of_one_stock_on_one_day_are_refused_as_not_supported_yet() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let of_split = sent(
        &app,
        &admin,
        Method::POST,
        (SPLITS, Some(row("2026-10-30", (2, 1), "split"))),
    );
    assert_eq!(of_split.await.status, 201);
    let words = "M&M has a row on 2026-10-30 already, and two events of one stock on one day are not supported yet";
    let beside = sent(
        &app,
        &admin,
        Method::POST,
        (SPLITS, Some(demerger("2.6634"))),
    )
    .await;
    assert_eq!(beside.status, 409, "{}", beside.text);
    assert_eq!(beside.body["error"]["message"], words);
    let mut later = demerger("2.6634");
    later["first_day"] = json!("2026-10-29");
    let later = sent(&app, &admin, Method::POST, (SPLITS, Some(later))).await;
    let one = format!("{SPLITS}/{}", later.body["id"]);
    let moved = sent(
        &app,
        &admin,
        Method::PATCH,
        (&one, Some(demerger("2.6634"))),
    )
    .await;
    assert_eq!(moved.status, 409, "{}", moved.text);
    assert_eq!(moved.body["error"]["message"], words);
    app.stop().await;
}

#[tokio::test]
async fn a_rights_issue_or_a_demerger_is_not_confirmed_as_a_bonus() {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    lot_known(&app, &admin).await;
    let added = sent(
        &app,
        &admin,
        Method::POST,
        (SPLITS, Some(demerger("2.6634"))),
    )
    .await;
    let confirming = format!("{SPLITS}/{}/confirm", added.body["id"]);
    let mut seen = added.body.clone();
    seen["kind"] = json!("bonus");
    let refused = sent(&app, &admin, Method::POST, (&confirming, Some(seen))).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let told = &refused.body["error"]["details"][0];
    assert_eq!(told["path"], "kind");
    assert_eq!(
        told["problem"],
        "split, for a rights issue or a demerger, never bonus"
    );
    app.stop().await;
}
