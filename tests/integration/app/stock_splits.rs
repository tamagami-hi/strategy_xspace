use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::{RUNS, post_run};
use crate::runs_hybrid_stock::{equity_from_0915, over_both_days, stock_app};
use crate::runs_ohlc::strategy_of;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::json::read_json;
use time::Duration;
use time::macros::datetime;
use uuid::Uuid;

const REPLAYS: &str = "/api/v1/replays";
const WORDS: &str = "M&M: before its 1:1 bonus of 2026-10-30; its shares, futures and options are on two price scales";
const LEFT_OUT: &str = "1 day left out: M&M before its 1:1 bonus of 2026-10-30";
const ACROSS: &str = "1 position left out: held across a split or bonus";

async fn split_app(confirmed: bool) -> (TestApp, Auth) {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    for (kind, lot) in [("equity", 1), ("stock_future", 200)] {
        let row = json!({
            "underlying": "M&M", "instrument_kind": kind, "lot_size": lot,
            "first_expiry": "2026-10-01", "note": "test",
        });
        let path = "/api/v1/admin/lot-sizes";
        let added = app.call(Method::POST, path, &admin, Some(row)).await;
        assert_eq!(added.status, 201, "{}", added.text);
    }
    sqlx::query(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, \
         entered_at, confirmed_by, confirmed_at) \
         select 'M&M', '2026-10-30', 2, 1, 'bonus', 'test', now(), \
         case when $1 then id end, case when $1 then now() end \
         from users where username = 'admin'",
    )
    .bind(confirmed)
    .execute(&app.pool)
    .await
    .unwrap();
    (app, admin)
}

async fn ran(app: &TestApp, admin: &Auth, spec: Value) -> (Uuid, RunRecord) {
    let strategy = strategy_of(app, admin, spec).await;
    let posted = post_run(app, admin, over_both_days(strategy)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "admin").await.id, run);
    (run, read_json(&folder.join(RUN_FILE)).unwrap())
}

async fn read(app: &TestApp, admin: &Auth, path: String) -> Value {
    let reply = app.call(Method::GET, &path, admin, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

fn labels(metrics: &Value) -> Vec<&str> {
    let labels = metrics["labels"].as_array().unwrap().iter();
    labels.filter_map(Value::as_str).collect()
}

fn future() -> Value {
    equity_from_0915(json!({ "type": "future", "slot": "current" }))
}

#[tokio::test]
async fn a_run_reads_the_confirmed_rows_as_they_are_when_it_starts_and_keeps_them() {
    let (app, admin) = split_app(true).await;
    let (run, record) = ran(&app, &admin, future()).await;
    let kept = record.splits.unwrap();
    assert_eq!((kept.len(), kept[0].confirmed), (1, true));
    let out = &record.left_out[0];
    assert_eq!(
        (out.status.as_str(), out.detail.as_str()),
        ("before_split", WORDS)
    );
    let daily = read(&app, &admin, format!("{RUNS}/{run}/daily")).await;
    assert_eq!(daily["days"][0]["left_out"]["detail"], WORDS);
    assert_eq!(daily["days"][0]["status"], "no_data");
    let base = read(&app, &admin, format!("{RUNS}/{run}/metrics")).await;
    assert!(labels(&base["metrics"]).contains(&LEFT_OUT));
    let path = format!("{RUNS}/{run}/adjustments");
    let body = Some(json!({ "settings": {} }));
    let adjusted = app.call(Method::POST, &path, &admin, body).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    assert!(labels(&adjusted.body["metrics"]).contains(&LEFT_OUT));
    app.stop().await;
}

#[tokio::test]
async fn a_share_held_over_the_split_is_named_in_every_view_by_its_own_reason() {
    let (app, admin) = split_app(true).await;
    let mut spec = equity_from_0915(json!({ "type": "equity" }));
    spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:02" });
    spec["timing"]["exit_time"] = Value::Null;
    spec["timing"]["no_reentry_after"] = Value::Null;
    spec["filters"]["weekdays"] = json!(["thu"]);
    let (run, record) = ran(&app, &admin, spec).await;
    let cycle = &record.left_out_cycles.unwrap()[0];
    let held = "held across its 1:1 bonus of 2026-10-30";
    assert_eq!(cycle.reason.as_deref(), Some(held));
    let daily = read(&app, &admin, format!("{RUNS}/{run}/daily")).await;
    assert_eq!(daily["left_out_cycles"][0]["reason"], held);
    let path = format!("{RUNS}/{run}/adjustments");
    let body = Some(json!({ "settings": {} }));
    let adjusted = app.call(Method::POST, &path, &admin, body).await;
    let said = labels(&adjusted.body["metrics"]);
    assert!(said.contains(&ACROSS), "{said:?}");
    assert!(!said.iter().any(|label| label.contains("had no price")));
    app.stop().await;
}

#[tokio::test]
async fn a_proposed_row_runs_every_day_and_is_named() {
    let (app, admin) = split_app(false).await;
    let (run, record) = ran(&app, &admin, future()).await;
    assert!(record.left_out.is_empty());
    let base = read(&app, &admin, format!("{RUNS}/{run}/metrics")).await;
    let said = "a bonus of M&M on 2026-10-30 is proposed and not confirmed";
    assert!(labels(&base["metrics"]).contains(&said));
    app.stop().await;
}

#[tokio::test]
async fn a_replay_of_a_day_before_the_split_refuses_the_future_by_name_and_takes_the_shares() {
    let (app, admin) = split_app(true).await;
    let asked = |strategy: Uuid, date: &str| {
        json!({
            "date": date, "underlying": "M&M",
            "strategy": {
                "strategy_id": strategy, "strategy_version": 1,
                "fill_model": "next_touch", "capital_paise": 50_000_000,
            },
        })
    };
    let on_future = strategy_of(&app, &admin, future()).await;
    let refused = app
        .call(
            Method::POST,
            REPLAYS,
            &admin,
            Some(asked(on_future, "2026-10-29")),
        )
        .await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "not_backtestable");
    assert_eq!(refused.body["error"]["message"], WORDS);
    let shares = equity_from_0915(json!({ "type": "equity" }));
    let on_shares = strategy_of(&app, &admin, shares).await;
    for (strategy, date) in [(on_shares, "2026-10-29"), (on_future, "2026-10-30")] {
        let opened = app
            .call(Method::POST, REPLAYS, &admin, Some(asked(strategy, date)))
            .await;
        assert_eq!(opened.status, 201, "{date}: {}", opened.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn a_removed_row_leaves_its_day_free_and_two_in_force_never_share_one() {
    let (app, admin) = split_app(true).await;
    let entered = "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, \
        source, entered_at) values ('M&M', '2026-10-30', 2, 1, 'bonus', 'test', now())";
    let taken = sqlx::query(entered).execute(&app.pool).await.unwrap_err();
    assert!(taken.as_database_error().unwrap().is_unique_violation());
    sqlx::query("update stock_splits set removed_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
    let removed = ssp_app::db::stock_splits::rows(&app.pool).await.unwrap();
    assert!(removed.is_empty());
    sqlx::query(entered).execute(&app.pool).await.unwrap();
    let again = ssp_app::db::stock_splits::rows(&app.pool).await.unwrap();
    assert_eq!((again.len(), again[0].confirmed), (1, false));
    let (_, record) = ran(&app, &admin, future()).await;
    assert_eq!(record.splits, Some(again));
    app.stop().await;
}

#[tokio::test]
async fn a_run_queued_before_the_confirmation_reads_it_when_it_is_claimed() {
    let (app, admin) = split_app(false).await;
    let hold = Some(json!({ "value": true }));
    let path = "/api/v1/admin/settings/market_hours_hold";
    let held = app.call(Method::PUT, path, &admin, hold).await;
    assert_eq!(held.status, 200, "{}", held.text);
    let monday = datetime!(2026-11-02 10:00 +05:30);
    app.clock.advance(monday - app.clock.now());
    let strategy = strategy_of(&app, &admin, future()).await;
    let posted = post_run(&app, &admin, over_both_days(strategy)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let waiting = "select status from runs where id = $1";
    let status: String = sqlx::query_scalar(waiting)
        .bind(run)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(status, "queued");
    sqlx::query(
        "update stock_splits set confirmed_at = now(), \
         confirmed_by = (select id from users where username = 'admin')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    app.clock.advance(Duration::hours(6));
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "admin").await.id, run);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    assert_eq!(record.left_out[0].status, "before_split");
    app.stop().await;
}

#[tokio::test]
async fn a_version_says_whether_it_trades_or_reads_futures_or_options() {
    let app = stock_app().await;
    let admin = app.admin().await;
    let shares = equity_from_0915(json!({ "type": "equity" }));
    let mut reading = shares.clone();
    reading["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:00"] });
    let condition = "future(\"current\").ltp > spot";
    reading["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    for (spec, wanted) in [(shares, false), (reading, true), (future(), true)] {
        let strategy = strategy_of(&app, &admin, spec).await;
        let path = format!("/api/v1/strategies/{strategy}/versions/1");
        let version = read(&app, &admin, path).await;
        assert_eq!(version["reads_derivatives"], wanted, "{version}");
    }
    app.stop().await;
}
