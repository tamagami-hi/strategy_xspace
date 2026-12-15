use super::attached::{post, wait_for};
use super::{control, listen};
use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_hybrid_stock::{equity_from_0915, over_both_days, stock_app};
use crate::runs_ohlc::strategy_of;
use crate::store_jobs::settled;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::table::read_table;
use uuid::Uuid;

const KIND: &str = "filter_not_applied";
const DAY_MS: i64 = 86_400_000;

async fn dte_on_an_equity() -> (TestApp, Auth, Uuid, Event) {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'equity', 1, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let mut spec = equity_from_0915(json!({ "type": "equity" }));
    spec["filters"]["dte"] = json!([0, 1]);
    let strategy = strategy_of(&app, &admin, spec).await;
    let mut body = over_both_days(strategy);
    body["accepted_warnings"] = json!(["W_DTE_NO_EXPIRY"]);
    let posted = post_run(&app, &admin, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "admin").await.id, run);
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    let named: Vec<&Event> = events.iter().filter(|event| event.kind == KIND).collect();
    assert_eq!(named.len(), 1, "{events:?}");
    let event = named[0].clone();
    (app, admin, strategy, event)
}

async fn heard_events(app: &TestApp, auth: &Auth, body: Value) -> Vec<Value> {
    let reply = post(app, auth, body).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(app, auth, &id).await;
    let moved = control(app, auth, &id, json!({"action": "seek", "ts": last})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    wait_for(&heard, "end").await;
    let events = heard.rows("event", "events");
    heard.hang_up();
    events
}

fn said(event: &Event, ts: i64) -> Value {
    json!({
        "ts": ts, "kind": KIND, "leg": null, "security_id": null, "detail": event.detail,
    })
}

fn named(events: &[Value]) -> Vec<Value> {
    let kind = |event: &&Value| event["kind"] == KIND;
    events.iter().filter(kind).cloned().collect()
}

#[tokio::test]
async fn a_candle_day_s_replay_says_the_dte_filter_is_not_applied_once_at_its_start() {
    let (app, admin, strategy, event) = dte_on_an_equity().await;
    let body = json!({
        "date": "2026-10-29", "underlying": "M&M", "source": "candles",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1, "capital_paise": 50_000_000,
            "fill_model": "next_bar_open", "fill_delay_seconds": 0, "bar_timeframe": "1m",
            "candles": { "path": "adverse", "slippage_paise": 50 },
        },
    });
    let events = heard_events(&app, &admin, body).await;
    assert_eq!(named(&events), [said(&event, event.ts)], "{events:?}");
    assert_eq!(events[0]["kind"], KIND, "{events:?}");
    app.stop().await;
}

#[tokio::test]
async fn a_per_second_day_s_replay_says_the_dte_filter_is_not_applied_once_at_its_start() {
    let (app, admin, strategy, event) = dte_on_an_equity().await;
    let body = json!({
        "date": "2026-10-30", "underlying": "M&M",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1, "capital_paise": 50_000_000,
            "fill_model": "next_touch",
        },
    });
    let events = heard_events(&app, &admin, body).await;
    assert_eq!(
        named(&events),
        [said(&event, event.ts + DAY_MS)],
        "{events:?}"
    );
    assert_eq!(events[0]["kind"], KIND, "{events:?}");
    app.stop().await;
}
